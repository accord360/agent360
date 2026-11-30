use agent360_core::{ModelResult, ProviderError, ProviderErrorKind as Kind};
use reqwest::{
    Url,
    blocking::Client,
    header::{HeaderMap, HeaderValue},
};
use serde_json::Value;
use std::{fmt, io::Read, time::Duration};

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
    pub(crate) fn bearer(&self) -> ModelResult<HeaderValue> {
        let mut value =
            HeaderValue::from_bytes([b"Bearer ", self.0.as_bytes()].concat().as_slice())
                .map_err(|_| ProviderError::new("openai", Kind::InvalidConfiguration))?;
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
    pub fn post(&self, segments: &[&str], headers: HeaderMap, body: &Value) -> ModelResult<Value> {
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
        response
            .by_ref()
            .take(self.limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| {
                self.error(
                    if e.kind() == std::io::ErrorKind::TimedOut
                        || e.to_string().contains("timed out")
                    {
                        Kind::Timeout
                    } else {
                        Kind::Transport
                    },
                )
            })?;
        if bytes.len() > self.limit {
            return Err(self.error(Kind::MalformedResponse));
        }
        serde_json::from_slice(&bytes).map_err(|_| self.error(Kind::MalformedResponse))
    }
    fn error(&self, kind: Kind) -> ProviderError {
        ProviderError::new(self.provider, kind)
    }
}
