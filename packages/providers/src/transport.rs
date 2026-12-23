use agent360_core::{ModelResult, ProviderError, ProviderErrorKind as Kind};
use reqwest::{
    Client, Url,
    header::{HeaderMap, HeaderValue},
};
use serde_json::Value;
use std::{fmt, time::Duration};

#[derive(Clone)]
pub struct ApiKey(HeaderValue);
impl ApiKey {
    pub fn new(value: impl AsRef<str>) -> ModelResult<Self> {
        let value = value.as_ref();
        if value.trim().is_empty() {
            return Err(ProviderError::new(
                "configuration",
                Kind::InvalidConfiguration,
            ));
        }
        let mut header = HeaderValue::from_str(value)
            .map_err(|_| ProviderError::new("configuration", Kind::InvalidConfiguration))?;
        header.set_sensitive(true);
        Ok(Self(header))
    }
    pub(crate) fn header(&self) -> HeaderValue {
        self.0.clone()
    }
    pub(crate) fn bearer(&self, provider: &str) -> ModelResult<HeaderValue> {
        let mut value =
            HeaderValue::from_bytes([b"Bearer ", self.0.as_bytes()].concat().as_slice())
                .map_err(|_| ProviderError::new(provider, Kind::InvalidConfiguration))?;
        value.set_sensitive(true);
        Ok(value)
    }
}
impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey([REDACTED])")
    }
}

#[derive(Debug, Clone)]
pub struct TransportConfig {
    /// API root including version, for example https://api.openai.com/v1/.
    pub base_url: String,
    pub timeout: Duration,
    pub max_response_bytes: usize,
    /// Explicitly permit HTTP only for localhost/loopback protocol fixtures.
    pub allow_loopback_http: bool,
}
impl TransportConfig {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            timeout: Duration::from_secs(60),
            max_response_bytes: 8 * 1024 * 1024,
            allow_loopback_http: false,
        }
    }
}

pub(crate) struct Transport {
    client: Client,
    base: Url,
    limit: usize,
    provider: &'static str,
}
impl Transport {
    pub fn new(provider: &'static str, config: TransportConfig) -> ModelResult<Self> {
        let invalid = || ProviderError::new(provider, Kind::InvalidConfiguration);
        let mut base = Url::parse(&config.base_url).map_err(|_| invalid())?;
        let loopback = base.host_str().is_some_and(|h| {
            h == "localhost"
                || h.trim_matches(['[', ']'])
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        });
        if (base.scheme() != "https"
            && !(base.scheme() == "http" && config.allow_loopback_http && loopback))
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || config.timeout.is_zero()
            || config.max_response_bytes == 0
            || config.max_response_bytes == usize::MAX
        {
            return Err(invalid());
        }
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        let client = Client::builder()
            .timeout(config.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .map_err(|_| invalid())?;
        Ok(Self {
            client,
            base,
            limit: config.max_response_bytes,
            provider,
        })
    }
    pub fn post(
        &self,
        segments: &[&str],
        headers: HeaderMap,
        body: &Value,
        control: Option<&agent360_core::ExecutionControl>,
    ) -> ModelResult<Value> {
        agent360_core::telemetry::observe_model(agent360_core::telemetry::PROVIDER_HTTP, |_| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| self.error(Kind::Transport))?;
            runtime.block_on(async {
                let request = self.post_async(segments, headers, body);
                tokio::pin!(request);
                loop {
                    if let Some(control) = control
                        && let Err(error) = control.check()
                    {
                        return Err(self.error(
                            match agent360_core::StopReason::from_error(&error) {
                                Some(agent360_core::StopReason::Cancelled) => Kind::Cancelled,
                                _ => Kind::DeadlineExceeded,
                            },
                        ));
                    }
                    tokio::select! {
                        result = &mut request => return result,
                        _ = tokio::time::sleep(Duration::from_millis(20)) => {}
                    }
                }
            })
        })
    }
    async fn post_async(
        &self,
        segments: &[&str],
        headers: HeaderMap,
        body: &Value,
    ) -> ModelResult<Value> {
        let mut url = self.base.clone();
        {
            let mut path = url
                .path_segments_mut()
                .map_err(|_| self.error(Kind::InvalidConfiguration))?;
            path.pop_if_empty();
            for segment in segments {
                path.push(segment);
            }
        }
        let mut response = self
            .client
            .post(url)
            .headers(headers)
            .json(body)
            .send()
            .await
            .map_err(|e| {
                self.error(if e.is_timeout() {
                    Kind::Timeout
                } else {
                    Kind::Transport
                })
            })?;
        let status = response.status();
        if !status.is_success() {
            let kind = match status.as_u16() {
                401 => Kind::Authentication,
                403 => Kind::Permission,
                429 => Kind::RateLimit,
                500..=599 => Kind::Server,
                300..=399 => Kind::Transport,
                _ => Kind::InvalidRequest,
            };
            let mut e = self.error(kind);
            e.status = Some(status.as_u16());
            e.retry_after_seconds = response
                .headers()
                .get("retry-after")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.parse().ok());
            return Err(e);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| {
            self.error(if e.is_timeout() {
                Kind::Timeout
            } else {
                Kind::Transport
            })
        })? {
            if chunk.len() > self.limit.saturating_sub(bytes.len()) {
                return Err(self.error(Kind::MalformedResponse));
            }
            bytes.extend_from_slice(&chunk);
        }
        if bytes.len() > self.limit {
            return Err(self.error(Kind::MalformedResponse));
        }
        serde_json::from_slice(&bytes).map_err(|_| self.error(Kind::MalformedResponse))
    }
    fn error(&self, kind: Kind) -> ProviderError {
        ProviderError::new(self.provider, kind)
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::mpsc,
        thread,
        time::Instant,
    };
    #[test]
    fn controls_interrupt_headers_and_body_waits_without_retry() {
        for body_started in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let (seen, received) = mpsc::channel();
            let server = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut bytes = Vec::new();
                let mut buffer = [0; 1024];
                while !bytes.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = stream.read(&mut buffer).unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&buffer[..n]);
                }
                if body_started {
                    stream
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10000\r\n\r\n{")
                        .unwrap();
                }
                seen.send(()).unwrap();
                thread::sleep(Duration::from_millis(250));
            });
            let mut config = TransportConfig::new(format!("http://{address}/"));
            config.allow_loopback_http = true;
            let transport = Transport::new("fixture", config).unwrap();
            let control = agent360_core::ExecutionControl::default();
            let stopping = control.clone();
            let request = thread::spawn(move || {
                transport.post(
                    &["model"],
                    HeaderMap::new(),
                    &serde_json::json!({}),
                    Some(&control),
                )
            });
            received.recv_timeout(Duration::from_secs(2)).unwrap();
            let started = Instant::now();
            stopping.cancel();
            assert_eq!(request.join().unwrap().unwrap_err().kind, Kind::Cancelled);
            assert!(started.elapsed() < Duration::from_secs(1));
            server.join().unwrap();
        }
    }
    #[test]
    fn deadline_interrupts_an_in_flight_http_wait() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let (seen, received) = mpsc::channel();
        let server = thread::spawn(move || {
            let start = Instant::now();
            let mut stream = loop {
                if let Ok((stream, _)) = listener.accept() {
                    break stream;
                }
                assert!(start.elapsed() < Duration::from_secs(3));
                thread::sleep(Duration::from_millis(5));
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut bytes = [0; 1024];
            assert!(stream.read(&mut bytes).unwrap() > 0);
            seen.send(()).unwrap();
            thread::sleep(Duration::from_millis(800));
        });
        let mut config = TransportConfig::new(format!("http://{address}/"));
        config.allow_loopback_http = true;
        let transport = Transport::new("fixture", config).unwrap();
        let request = thread::spawn(move || {
            let control =
                agent360_core::ExecutionControl::new(Some(agent360_core::unix_time_ms() + 300));
            transport.post(
                &["model"],
                HeaderMap::new(),
                &serde_json::json!({}),
                Some(&control),
            )
        });
        received.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(
            request.join().unwrap().unwrap_err().kind,
            Kind::DeadlineExceeded
        );
        server.join().unwrap();
    }

    #[test]
    fn expired_model_deadline_stops_before_a_network_request() {
        let transport =
            Transport::new("fixture", TransportConfig::new("https://unused.example/")).unwrap();
        let control = agent360_core::ExecutionControl::new(Some(
            agent360_core::unix_time_ms().saturating_sub(1),
        ));
        assert_eq!(
            transport
                .post(
                    &["model"],
                    HeaderMap::new(),
                    &serde_json::json!({}),
                    Some(&control)
                )
                .unwrap_err()
                .kind,
            Kind::DeadlineExceeded
        );
    }
}
