//! Presentation is a host policy, separate from the canonical A2UI messages.
use super::*;

/// Immutable validated content and a resolved tree with opaque action references.
/// Only the runtime can grant action tokens. No transport credentials are passed.
pub struct Validated<'a> {
    pub(super) card: &'a Card,
    pub(super) tree: Value,
}
impl Validated<'_> {
    pub fn messages(&self) -> &[Value] {
        &self.card.a2ui
    }
    pub fn summary(&self) -> &str {
        &self.card.fallback
    }
    pub fn tree(&self) -> &Value {
        &self.tree
    }
}
pub trait SurfaceConverter: Send + Sync {
    fn incremental(&self) -> bool {
        false
    }
    fn convert(&self, input: &Validated<'_>) -> Result<Value>;
}
#[derive(Default)]
pub struct ReactWeb;
impl SurfaceConverter for ReactWeb {
    fn incremental(&self) -> bool {
        true
    }
    fn convert(&self, input: &Validated<'_>) -> Result<Value> {
        Ok(input.tree().clone())
    }
}
#[derive(Default)]
pub struct Slack;
impl SurfaceConverter for Slack {
    fn convert(&self, input: &Validated<'_>) -> Result<Value> {
        if input.tree()["deleted"] == true {
            return Err(denied());
        }
        slack_view(input.tree())
    }
}
impl<S: RunStore> Application<'_, S> {
    pub fn set_surface_converter(
        &mut self,
        surface: &str,
        converter: impl SurfaceConverter + 'static,
    ) -> Result<()> {
        self.surface(surface)?;
        self.converters.insert(surface.into(), Arc::new(converter));
        Ok(())
    }
    pub fn surface_converter(&self, surface: &str) -> Result<&dyn SurfaceConverter> {
        if let Some(custom) = self.converters.get(surface) {
            return Ok(custom.as_ref());
        }
        match self.surface(surface)? {
            ChatSurface::Web => Ok(&ReactWeb),
            ChatSurface::Slack => Ok(&Slack),
        }
    }
}
/// Inert preview. The supplied converter receives placeholders that cannot authorize actions.
pub fn preview(content: &Content, converter: &dyn SurfaceConverter) -> Result<Value> {
    let card = content.canonical()?;
    let mut tree = card.render()?;
    fn inert(node: &mut Value) {
        if node["kind"] == "Button" {
            node["token"] = json!("preview");
        }
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                inert(child);
            }
        }
    }
    if let Some(root) = tree.get_mut("root") {
        inert(root);
    }
    let interactive = includes_token(&tree, "preview");
    let output = convert_or_fallback(&card, tree, converter, interactive)?;
    check(!interactive || includes_token(&output, "preview"))?;
    Ok(output)
}
pub(super) fn convert_or_fallback(
    card: &Card,
    tree: Value,
    converter: &dyn SurfaceConverter,
    interactive: bool,
) -> Result<Value> {
    match converter.convert(&Validated { card, tree }) {
        Ok(value) => Ok(value),
        Err(_)
            if card.allow_text
                && !interactive
                && !card.fallback.contains('@')
                && !card.fallback.contains("://") =>
        {
            Ok(json!({"fallback":card.fallback,"degraded":true,"reason":"unsupported layout"}))
        }
        Err(_) => Err(denied()),
    }
}
/// Project-authorized presentation. Slack receives only native blocks, never agent JSON.
fn slack_view(view: &Value) -> Result<Value> {
    fn add(node: &Value, blocks: &mut Vec<Value>) -> Result<()> {
        match node["kind"].as_str() {
            Some("Text") => blocks.push(json!({
                "type":"section",
                "text":{"type":"plain_text","emoji":false,"text":node["text"]}
            })),
            Some("Button") => {
                let token = node["token"].as_str().ok_or_else(denied)?;
                blocks.push(json!({
                    "type":"actions",
                    "elements":[{
                       "type":"button","action_id":"agent360_view","value":token,
                       "text":{"type":"plain_text","text":node["children"][0]["text"]}
                    }]
                }));
            }
            Some("Column" | "Row" | "Card") => {
                for child in node["children"].as_array().ok_or_else(denied)? {
                    add(child, blocks)?;
                }
            }
            _ => return Err(denied()),
        }
        check(blocks.len() <= 50)
    }
    let mut blocks = vec![];
    add(&view["root"], &mut blocks)?;
    let text = view["fallback"].as_str().ok_or_else(denied)?;
    check(!text.contains(['<', '>']) && !text.contains("://") && !text.contains('@'))?;
    Ok(
        json!({"text":text,"blocks":blocks,"mrkdwn":false,"link_names":false,"parse":"none","unfurl_links":false,"unfurl_media":false}),
    )
}
