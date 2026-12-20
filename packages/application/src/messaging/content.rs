//! A bounded, offline A2UI 1.0 profile. Only resolved presentation data leaves the renderer.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

pub const BASIC: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
fn invalid() -> Error {
    Error("invalid or unsupported A2UI content".into())
}
fn require(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}
pub(super) fn safe(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 3000
        && !s.contains(['<', '>'])
        && !s.chars().any(|c| c.is_control() && c != '\n')
}
fn identifier(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(invalid)
}
fn only(v: &Value, names: &[&str]) -> Result<()> {
    require(
        v.as_object()
            .is_some_and(|o| o.keys().all(|k| names.contains(&k.as_str()))),
    )
}
fn validator(raw: &str, catalog: bool) -> jsonschema::Validator {
    let common: Value = serde_json::from_str(include_str!("schemas/common_types.json")).unwrap();
    let id = common["$id"].as_str().unwrap().to_string();
    let mut schema: Value = serde_json::from_str(raw).unwrap();
    // The Basic Catalog resolves common_types relative to the protocol schema directory.
    if catalog {
        schema["$id"] = json!("https://a2ui.org/specification/v1_0/basic.json");
        schema["$ref"] = json!("#/$defs/anyComponent");
    }
    let registry = jsonschema::Registry::new()
        .add(&id, common)
        .unwrap()
        .prepare()
        .unwrap();
    jsonschema::options()
        .with_registry(&registry)
        .offline()
        .build(&schema)
        .expect("pinned schema")
}
static MESSAGE: LazyLock<jsonschema::Validator> =
    LazyLock::new(|| validator(include_str!("schemas/agent_to_renderer.json"), false));
static COMPONENT: LazyLock<jsonschema::Validator> =
    LazyLock::new(|| validator(include_str!("schemas/catalog.json"), true));
static ACTION: LazyLock<jsonschema::Validator> =
    LazyLock::new(|| validator(include_str!("schemas/renderer_to_agent.json"), false));
pub fn valid_event(event: &Value) -> bool {
    event.get("action").is_some() && ACTION.is_valid(event)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Content {
    Text(String),
    Ui(Card),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub a2ui: Vec<Value>,
    #[serde(alias = "text")]
    pub fallback: String,
    #[serde(default)]
    pub allow_text: bool,
}
/// Ordered UI operations and a standalone plain-text snapshot of the same revision.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MessageContent {
    pub a2ui: Vec<Value>,
    pub text: String,
}
impl From<Card> for MessageContent {
    fn from(card: Card) -> Self {
        Self {
            a2ui: card.a2ui,
            text: card.fallback,
        }
    }
}
impl From<String> for Content {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}
impl Content {
    pub fn text(s: impl Into<String>) -> Self {
        Self::Text(s.into())
    }
    pub fn a2ui_v1(messages: Vec<Value>, fallback: impl Into<String>) -> Result<Self> {
        let card = Card {
            a2ui: messages,
            fallback: fallback.into(),
            allow_text: false,
        };
        card.render()?;
        Ok(Self::Ui(card))
    }
    pub fn allow_text_fallback(mut self) -> Self {
        if let Self::Ui(card) = &mut self {
            card.allow_text = true;
        }
        self
    }
    pub fn canonical(&self) -> Result<Card> {
        let card = match self {
            Self::Text(s) => Card {
                a2ui: vec![text_frame(s, true)],
                fallback: s.clone(),
                allow_text: false,
            },
            Self::Ui(c) => c.clone(),
        };
        card.render()?;
        Ok(card)
    }
}
pub(super) fn text_frame(s: &str, first: bool) -> Value {
    let text = json!([{"id":"root","component":"Text","text":s}]);
    if first {
        json!({"version":"1.0","createSurface":{"surfaceId":"answer","catalogId":BASIC,"components":text}})
    } else {
        json!({"version":"1.0","updateComponents":{"surfaceId":"answer","components":text}})
    }
}
#[derive(Default, Clone)]
pub struct Region {
    id: Option<String>,
    nodes: BTreeMap<String, Value>,
    data: BTreeMap<String, Value>,
    deleted: bool,
    frames: Vec<Value>,
    bytes: usize,
}
impl Region {
    pub fn apply(&mut self, sequence: usize, message: Value) -> Result<Option<Value>> {
        if let Some(previous) = sequence.checked_sub(1).and_then(|i| self.frames.get(i)) {
            require(previous == &message)?;
            return Ok(None);
        }
        require(sequence == self.frames.len() + 1 && sequence <= 64 && !self.deleted)?;
        let mut candidate = self.clone();
        candidate.bytes += message.to_string().len();
        require(candidate.bytes <= 65536 && MESSAGE.is_valid(&message))?;
        candidate.update(&message)?;
        candidate.frames.push(message);
        let view = candidate.snapshot(false)?;
        *self = candidate;
        Ok(view)
    }
    fn update(&mut self, m: &Value) -> Result<()> {
        let op = [
            "createSurface",
            "updateComponents",
            "updateDataModel",
            "deleteSurface",
        ]
        .into_iter()
        .find(|k| m.get(k).is_some())
        .ok_or_else(invalid)?;
        let v = &m[op];
        let id = field(v, "surfaceId")?;
        require(identifier(id))?;
        if op == "createSurface" {
            require(
                self.id.is_none()
                    && v["catalogId"] == BASIC
                    && v["sendDataModel"] != true
                    && v.get("metadata").is_none(),
            )?;
            self.id = Some(id.into());
            if let Some(model) = v.get("dataModel") {
                self.replace_data(model)?;
            }
        } else {
            require(self.id.as_deref() == Some(id))?;
        }
        if op == "deleteSurface" {
            self.deleted = true;
            self.nodes.clear();
            self.data.clear();
            return Ok(());
        }
        if op == "updateDataModel" {
            let path = v["path"].as_str().unwrap_or("/");
            if path == "/" {
                self.replace_data(&v["value"])?;
            } else {
                let key = path
                    .strip_prefix('/')
                    .filter(|k| identifier(k))
                    .ok_or_else(invalid)?;
                if v["value"].is_null() {
                    self.data.remove(key);
                } else {
                    self.data.insert(key.into(), literal(&v["value"])?);
                }
            }
        }
        if let Some(items) = v["components"].as_array() {
            let mut seen = BTreeSet::new();
            for item in items {
                let id = field(item, "id")?;
                require(seen.insert(id) && identifier(id))?;
                let kind = field(item, "component")?;
                match kind {
                    "Text" => {
                        only(item, &["id", "component", "text"])?;
                        if item["text"].is_object() {
                            only(&item["text"], &["@path"])?;
                            require(
                                field(&item["text"], "@path")?
                                    .strip_prefix('/')
                                    .is_some_and(identifier),
                            )?;
                        } else {
                            literal(&item["text"])?;
                        }
                    }
                    "Card" => only(item, &["id", "component", "child"])?,
                    "Column" | "Row" => {
                        only(item, &["id", "component", "children"])?;
                        require(
                            item["children"]
                                .as_array()
                                .is_some_and(|v| !v.is_empty() && v.iter().all(Value::is_string)),
                        )?;
                    }
                    "Button" => {
                        only(item, &["id", "component", "child", "action"])?;
                        only(&item["action"], &["event"])?;
                        only(&item["action"]["event"], &["name"])?;
                        require(identifier(field(&item["action"]["event"], "name")?))?;
                    }
                    _ => return Err(invalid()),
                }
                require(COMPONENT.is_valid(item))?;
                self.nodes.insert(id.into(), item.clone());
                require(self.nodes.len() <= 64)?;
            }
        }
        Ok(())
    }
    fn replace_data(&mut self, v: &Value) -> Result<()> {
        self.data.clear();
        for (k, v) in v.as_object().ok_or_else(invalid)? {
            require(identifier(k))?;
            self.data.insert(k.clone(), literal(v)?);
        }
        Ok(())
    }
    fn node(&self, id: &str, seen: &mut BTreeSet<String>, depth: usize) -> Result<Option<Value>> {
        require(depth <= 12 && seen.insert(id.into()))?;
        let Some(item) = self.nodes.get(id) else {
            return Ok(None);
        };
        let kind = field(item, "component")?;
        let mut node = json!({"id":id,"kind":kind});
        if kind == "Text" {
            let text = if let Some(path) = item["text"]["@path"].as_str() {
                let Some(v) = self.data.get(&path[1..]) else {
                    return Ok(None);
                };
                v
            } else {
                &item["text"]
            };
            node["text"] = text.clone();
        } else {
            let ids = item["children"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![item["child"].clone()]);
            let mut children = vec![];
            for child in ids {
                let Some(child) =
                    self.node(child.as_str().ok_or_else(invalid)?, seen, depth + 1)?
                else {
                    return Ok(None);
                };
                children.push(child);
            }
            if kind == "Button" {
                require(
                    children[0]["kind"] == "Text"
                        && field(&children[0], "text")?.chars().count() <= 75,
                )?;
                node["event"] = item["action"]["event"]["name"].clone();
            }
            node["children"] = json!(children);
        }
        Ok(Some(node))
    }
    pub fn snapshot(&self, complete: bool) -> Result<Option<Value>> {
        if self.deleted {
            return Ok(Some(json!({"deleted":true})));
        }
        let mut seen = BTreeSet::new();
        let tree = self.node("root", &mut seen, 0)?;
        if complete {
            require(tree.is_some() && seen.len() == self.nodes.len())?;
        }
        Ok(tree.map(|root| json!({"surface":self.id,"root":root})))
    }
}
fn literal(v: &Value) -> Result<Value> {
    match v {
        Value::String(s) if safe(s) => Ok(v.clone()),
        Value::Number(_) | Value::Bool(_) => Ok(json!(v.to_string())),
        _ => Err(invalid()),
    }
}
impl Card {
    pub(super) fn render(&self) -> Result<Value> {
        require(safe(&self.fallback) && self.a2ui.len() <= 64)?;
        let mut region = Region::default();
        for (i, m) in self.a2ui.iter().enumerate() {
            region.apply(i + 1, m.clone())?;
        }
        let mut view = region.snapshot(true)?.ok_or_else(invalid)?;
        view["fallback"] = json!(self.fallback);
        view["allow_text"] = json!(self.allow_text);
        Ok(view)
    }
}
