use super::{Grant, denied};
use agent360_core::Result;
use reqwest::Url;
use std::collections::VecDeque;

pub struct BrowserSession {
    grant: Grant,
    origin: String,
    cookie: Option<String>,
}
/// Host transport must use an isolated client, disable redirects and return only
/// this origin's replacement cookie and a sanitized observation.
impl BrowserSession {
    pub fn new(run: &str, grant: Grant, url: &Url) -> Result<Self> {
        grant.check(run, "browse")?;
        if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
            return Err(denied());
        }
        Ok(Self {
            grant,
            origin: url.origin().ascii_serialization(),
            cookie: None,
        })
    }
    pub fn perform<T>(
        &mut self,
        run: &str,
        url: &Url,
        approve: impl FnOnce(&str, &Url) -> bool,
        send: impl FnOnce(&Url, Option<&str>) -> Result<(T, Option<String>)>,
    ) -> Result<T> {
        if self.grant.expired() {
            self.close();
            return Err(denied());
        }
        self.grant.check(run, "browse")?;
        if url.origin().ascii_serialization() != self.origin
            || url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || !approve(run, url)
        {
            return Err(denied());
        }
        self.grant.check(run, "browse")?;
        let (observation, cookie) = send(url, self.cookie.as_deref())?;
        if self.grant.expired() {
            self.close();
            return Err(denied());
        }
        if cookie
            .as_ref()
            .is_some_and(|c| c.len() > 4096 || c.contains(['\n', '\r']))
        {
            return Err(denied());
        }
        self.cookie = cookie;
        Ok(observation)
    }
    pub fn close(&mut self) {
        self.cookie = None;
        self.grant.revoke()
    }
}

#[derive(Clone, Copy)]
pub enum Channel {
    Capture,
    Synthesis,
    Playback,
}
impl Channel {
    fn permission(self) -> &'static str {
        match self {
            Self::Capture => "record",
            Self::Synthesis => "synthesize",
            Self::Playback => "play",
        }
    }
}
pub struct VoiceSession {
    grant: Grant,
    queues: [VecDeque<Vec<u8>>; 3],
}
impl VoiceSession {
    pub fn new(run: &str, grant: Grant) -> Result<Self> {
        grant.check(run, "audio")?;
        Ok(Self {
            grant,
            queues: Default::default(),
        })
    }
    fn queue(&mut self, run: &str, channel: Channel) -> Result<&mut VecDeque<Vec<u8>>> {
        if self.grant.expired() {
            self.interrupt();
            return Err(denied());
        }
        self.grant.check(run, channel.permission())?;
        Ok(&mut self.queues[channel as usize])
    }
    pub fn send(&mut self, run: &str, channel: Channel, frame: &[u8]) -> Result<()> {
        let q = self.queue(run, channel)?;
        if frame.is_empty() || frame.len() > 16384 || q.len() >= 16 {
            return Err(denied());
        }
        q.push_back(frame.to_vec());
        Ok(())
    }
    pub fn next_frame(&mut self, run: &str, channel: Channel) -> Result<Option<Vec<u8>>> {
        Ok(self.queue(run, channel)?.pop_front())
    }
    pub fn interrupt(&mut self) {
        for q in &mut self.queues {
            q.clear()
        }
    }
    pub fn revoke(&mut self) {
        self.grant.revoke();
        self.interrupt()
    }
    pub fn buffered(&mut self) -> usize {
        if self.grant.expired() {
            self.interrupt()
        }
        self.queues.iter().map(VecDeque::len).sum()
    }
}
