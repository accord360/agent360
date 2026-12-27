use super::*;
use serde_json::{Value, json};
/// Operators implement a confined, length-framed JSON-RPC transport. Enforce the deadline even when idle.
pub trait LanguageProvider: SandboxBackend {
    fn binary_revision(&self, server: &str) -> Result<String>;
    fn start(
        &self,
        server: &str,
        revision: &str,
        snapshot: &Manifest,
        expires: u64,
    ) -> Result<Box<dyn Duplex>>;
}
pub trait Duplex: Send {
    /// Complete initialization with read-only client capabilities before returning the first reply.
    fn exchange(&mut self, request: &[u8], max: usize, until: u64) -> Result<Vec<u8>>;
    fn stop(&mut self) -> Result<()>;
}
pub enum Inspect {
    Hover,
    Definitions,
    Implementations,
    Diagnostics,
}
pub enum Inspection {
    Text(String),
    Location {
        path: String,
        line: u32,
        character: u32,
    },
    Diagnostic {
        line: u32,
        message: String,
    },
}
const BASE: &str = "file:///project/";
pub struct LanguageSession<'a> {
    lease: &'a Lease,
    d: &'a SandboxSpec,
    b: &'a dyn LanguageProvider,
    pin: String,
    authority: String,
    g: Grant,
    expires: u64,
    io: Option<Box<dyn Duplex>>,
    serial: u32,
}
impl Lease {
    fn snapshot(&self, s: &Scope, d: &SandboxSpec) -> Result<Manifest> {
        let View::Shared { root } = &d.view else {
            return Err(denied());
        };
        if self.route(root)?.0.def.filesystem.mode != Access::ReadOnly {
            return Err(denied());
        }
        let prefix = format!("{}/", root.trim_end_matches('/'));
        let mut out = Manifest::new();
        for (path, f) in self.walk(s, std::slice::from_ref(root))? {
            let rel = path.strip_prefix(&prefix).ok_or_else(denied)?;
            out.insert(rel.to_string(), f.data);
        }
        Ok(out)
    }
    pub fn language_authority(
        &self,
        s: &Scope,
        d: &SandboxSpec,
        b: &dyn LanguageProvider,
    ) -> Result<String> {
        self.check(s, "inspect")?;
        if !self.request.inspect {
            return Err(denied());
        }
        let key = d.lsp.as_ref().ok_or_else(denied)?;
        let rev = b.binary_revision(key)?;
        if rev.is_empty() {
            return Err(denied());
        }
        hash(&(self.session_authority(s, d, b)?, rev, self.snapshot(s, d)?))
    }
    pub fn language<'a>(
        &'a self,
        s: &Scope,
        d: &'a SandboxSpec,
        b: &'a dyn LanguageProvider,
        g: &Grant,
    ) -> Result<LanguageSession<'a>> {
        let authority = self.language_authority(s, d, b)?;
        g.check(&authority, "inspect")?;
        let pin = b.binary_revision(d.lsp.as_ref().ok_or_else(denied)?)?;
        Ok(LanguageSession {
            lease: self,
            d,
            b,
            pin,
            authority,
            g: g.clone(),
            expires: self
                .pin
                .expires
                .min(g.expires)
                .min(unix_time_ms() + d.timeout_ms),
            io: None,
            serial: 0,
        })
    }
}
fn cursor(v: &Value) -> Result<(u32, u32)> {
    let get = |key: &str| {
        v[key]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(denied)
    };
    Ok((get("line")?, get("character")?))
}
fn position(bytes: &[u8], line: u32, ch: u32) -> Result<()> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| denied())?
        .split('\n')
        .nth(line as usize)
        .ok_or_else(denied)?
        .trim_end_matches('\r');
    let mut n = 0;
    for c in text.chars() {
        if n == ch {
            return Ok(());
        }
        n += c.len_utf16() as u32
    }
    if n == ch { Ok(()) } else { Err(denied()) }
}
impl LanguageSession<'_> {
    fn verify(&self, s: &Scope) -> Result<Manifest> {
        self.g.check(&self.authority, "inspect")?;
        if unix_time_ms() >= self.expires || self.serial >= 64 || !self.lease.request.inspect {
            return Err(denied());
        }
        self.lease.check(s, "inspect")?;
        let key = self.d.lsp.as_ref().ok_or_else(denied)?;
        let snapshot = self.lease.snapshot(s, self.d)?;
        if self.b.binary_revision(key)? != self.pin
            || hash(&(
                self.lease.session_authority(s, self.d, self.b)?,
                &self.pin,
                &snapshot,
            ))? != self.authority
        {
            return Err(Error("stale_revision".into()));
        }
        Ok(snapshot)
    }
    pub fn query(
        &mut self,
        s: &Scope,
        op: Inspect,
        path: &str,
        line: u32,
        ch: u32,
    ) -> Result<Vec<Inspection>> {
        if s != &self.lease.owner {
            return Err(denied());
        }
        let out = self.exchange(s, op, path, line, ch);
        if out.is_err() {
            self.shutdown()?
        }
        out
    }
    fn exchange(
        &mut self,
        s: &Scope,
        op: Inspect,
        path: &str,
        line: u32,
        ch: u32,
    ) -> Result<Vec<Inspection>> {
        let snapshot = self.verify(s)?;
        let View::Shared { root } = &self.d.view else {
            return Err(denied());
        };
        let prefix = format!("{}/", root.trim_end_matches('/'));
        let rel = path.strip_prefix(&prefix).ok_or_else(denied)?;
        let bytes = snapshot.get(rel).ok_or_else(denied)?;
        position(bytes, line, ch)?;
        let method = match op {
            Inspect::Hover => "hover",
            Inspect::Definitions => "definition",
            Inspect::Implementations => "implementation",
            Inspect::Diagnostics => "diagnostic",
        };
        self.serial += 1;
        let mut params = json!({"textDocument":{"uri":format!("{BASE}{rel}")}});
        if !matches!(op, Inspect::Diagnostics) {
            params["position"] = json!({"line":line,"character":ch})
        }
        let request=serde_json::to_vec(&json!({"jsonrpc":"2.0","id":self.serial,"method":format!("textDocument/{method}"),"params":params})).map_err(|_|denied())?;
        if self.io.is_none() {
            self.io = Some(
                self.b
                    .start(
                        self.d.lsp.as_ref().ok_or_else(denied)?,
                        &self.pin,
                        &snapshot,
                        self.expires,
                    )
                    .map_err(|_| denied())?,
            );
        }
        let limit = self.d.max_output_bytes.min(65536);
        let data = self
            .io
            .as_mut()
            .ok_or_else(denied)?
            .exchange(&request, limit, self.expires)
            .map_err(|_| denied())?;
        if data.len() > limit {
            return Err(denied());
        }
        self.verify(s)?;
        let response: Value = serde_json::from_slice(&data).map_err(|_| denied())?;
        if response["jsonrpc"] != "2.0"
            || response["id"] != self.serial
            || response
                .as_object()
                .is_none_or(|v| v.len() != 3 || !v.contains_key("result"))
        {
            return Err(denied());
        }
        let r = &response["result"];
        if r.is_null() {
            return Ok(vec![]);
        }
        let mut out = vec![];
        match op {
            Inspect::Hover => {
                let text = r["contents"]
                    .as_str()
                    .or_else(|| r["contents"]["value"].as_str())
                    .ok_or_else(denied)?;
                out.push(Inspection::Text(text.into()))
            }
            Inspect::Definitions | Inspect::Implementations => {
                let locations = r
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(std::slice::from_ref(r));
                for loc in locations.iter().take(64) {
                    let Some(target) = loc["uri"].as_str().and_then(|u| u.strip_prefix(BASE))
                    else {
                        continue;
                    };
                    let Some(doc) = snapshot.get(target) else {
                        continue;
                    };
                    let (line, character) = cursor(&loc["range"]["start"])?;
                    position(doc, line, character)?;
                    out.push(Inspection::Location {
                        path: format!("{prefix}{target}"),
                        line,
                        character,
                    });
                }
            }
            Inspect::Diagnostics => {
                for row in r["items"].as_array().ok_or_else(denied)?.iter().take(64) {
                    let (line, character) = cursor(&row["range"]["start"])?;
                    position(bytes, line, character)?;
                    out.push(Inspection::Diagnostic {
                        line,
                        message: row["message"].as_str().ok_or_else(denied)?.into(),
                    })
                }
            }
        }
        Ok(out)
    }
    pub fn close(&mut self, s: &Scope) -> Result<()> {
        if s != &self.lease.owner {
            return Err(denied());
        }
        self.shutdown()
    }
    fn shutdown(&mut self) -> Result<()> {
        self.expires = 0;
        if let Some(mut io) = self.io.take() {
            io.stop().map_err(|_| Error("cleanup_required".into()))?
        }
        Ok(())
    }
}
impl Drop for LanguageSession<'_> {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}
