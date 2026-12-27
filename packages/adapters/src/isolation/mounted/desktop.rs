use super::*;
pub trait DesktopProvider: SandboxBackend {
    fn open_screen(&self, partition: &str, expires: u64) -> Result<Box<dyn Screen>>;
}
pub trait Screen: Send {
    fn capture(&mut self, max_bytes: usize) -> Result<Frame>;
    fn send(&mut self, input: &Gesture) -> Result<()>;
    fn close(&mut self) -> Result<()>;
}
pub struct Frame {
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}
#[derive(Serialize)]
pub enum Gesture {
    Click(u16, u16),
    Type(String),
}
pub struct Desktop<'a> {
    lease: &'a Lease,
    b: &'a dyn DesktopProvider,
    caps: Capabilities,
    session: Option<Box<dyn Screen>>,
    nonce: String,
    expires: u64,
    size: Option<(u16, u16)>,
    max: usize,
    approved: Grant,
    partition: String,
}
impl Lease {
    pub(super) fn service_binding(
        &self,
        s: &Scope,
        d: &SandboxSpec,
        b: &dyn SandboxBackend,
    ) -> Result<Capabilities> {
        d.validate(&self.spec)?;
        if s.authority(&d.workspace, &self.spec, &self.request)? != self.pin.owner {
            return Err(denied());
        }
        let c = b.capabilities()?;
        c.validate(d)?;
        if !c.isolated {
            return Err(denied());
        }
        Ok(c)
    }
    pub fn desktop<'a>(
        &'a self,
        s: &Scope,
        d: &SandboxSpec,
        b: &'a dyn DesktopProvider,
        approved: &Grant,
    ) -> Result<Desktop<'a>> {
        self.check(s, "observe")?;
        if !self.request.observe || !d.desktop {
            return Err(denied());
        }
        let caps = self.service_binding(s, d, b)?;
        let partition = self.session_authority(s, d, b)?;
        approved.check(&partition, "desktop")?;
        let nonce = nonce()?;
        let expires = self
            .pin
            .expires
            .min(approved.expires)
            .min(unix_time_ms() + d.timeout_ms);
        let session = b
            .open_screen(&hash(&(&partition, &nonce))?, expires)
            .map_err(|_| denied())?;
        Ok(Desktop {
            lease: self,
            b,
            caps,
            session: Some(session),
            nonce,
            expires,
            size: None,
            max: d.max_output_bytes,
            approved: approved.clone(),
            partition,
        })
    }
    pub fn session_authority(
        &self,
        s: &Scope,
        d: &SandboxSpec,
        b: &dyn SandboxBackend,
    ) -> Result<String> {
        self.check(s, "open")?;
        hash(&(&self.pin, d, self.service_binding(s, d, b)?))
    }
}
impl Desktop<'_> {
    fn check(&self, s: &Scope) -> Result<()> {
        self.lease.check(s, "observe")?;
        self.approved.check(&self.partition, "desktop")?;
        if self.session.is_none()
            || unix_time_ms() >= self.expires
            || self.b.capabilities()? != self.caps
        {
            return Err(denied());
        }
        Ok(())
    }
    pub fn capture(&mut self, s: &Scope) -> Result<Frame> {
        self.check(s)?;
        self.size = None;
        self.nonce = nonce()?;
        let f = self
            .session
            .as_mut()
            .ok_or_else(denied)?
            .capture(self.max)
            .map_err(|_| denied())?;
        self.check(s)?;
        if !(1..=4096).contains(&f.width)
            || !(1..=4096).contains(&f.height)
            || f.rgba.len() > self.max
            || f.rgba.len() != usize::from(f.width) * usize::from(f.height) * 4
        {
            return Err(denied());
        }
        self.size = Some((f.width, f.height));
        Ok(f)
    }
    pub fn intent(&self, s: &Scope, input: &Gesture) -> Result<String> {
        self.check(s)?;
        self.lease.check(s, "interact")?;
        let (w, h) = self.size.ok_or_else(denied)?;
        if !self.lease.request.interact
            || match input {
                Gesture::Click(x, y) => *x >= w || *y >= h,
                Gesture::Type(t) => {
                    t.len() > 256 || t.is_empty() || t.chars().any(char::is_control)
                }
            }
        {
            return Err(denied());
        }
        hash(&(&self.partition, &self.nonce, input))
    }
    pub fn send(&mut self, s: &Scope, input: &Gesture, confirm: &Grant) -> Result<()> {
        confirm.check(&self.intent(s, input)?, "confirm")?;
        self.nonce = nonce()?;
        self.size = None;
        self.session
            .as_mut()
            .ok_or_else(denied)?
            .send(input)
            .map_err(|_| denied())
    }
    pub fn close(&mut self, s: &Scope) -> Result<()> {
        if s != &self.lease.owner {
            return Err(denied());
        }
        if let Some(mut session) = self.session.take() {
            session
                .close()
                .map_err(|_| Error("cleanup_required".into()))?
        }
        Ok(())
    }
}
impl Drop for Desktop<'_> {
    fn drop(&mut self) {
        let _ = self.close(&self.lease.owner);
    }
}
