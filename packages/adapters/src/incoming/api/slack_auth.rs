//! Slack HTTP signatures are verified against the exact body before normalization.
use crate::incoming::api::{
    constants,
    http::{HeaderMap, SlackVerifier},
};
use agent360_core::{Error, Result};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

pub struct SlackSigningVerifier {
    secret: Vec<u8>,
    clock: fn() -> i64,
}
impl SlackSigningVerifier {
    pub fn new(secret: impl Into<String>) -> Result<Self> {
        Self::with_clock(secret, || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64
        })
    }
    pub fn with_clock(secret: impl Into<String>, clock: fn() -> i64) -> Result<Self> {
        let secret = secret.into();
        if secret.is_empty() {
            return Err(Error("Slack signing secret must not be empty".into()));
        }
        Ok(Self {
            secret: secret.into_bytes(),
            clock,
        })
    }
}
impl SlackVerifier for SlackSigningVerifier {
    fn verify(&self, headers: &HeaderMap, body: &[u8]) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::SLACK_AUTH, || {
            let timestamp = headers
                .get(constants::SLACK_TIMESTAMP_HEADER)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error("Slack timestamp missing".into()))?;
            let seconds: i64 = timestamp
                .parse()
                .map_err(|_| Error("invalid Slack timestamp".into()))?;
            if (self.clock)().abs_diff(seconds) > constants::SLACK_REPLAY_WINDOW_SECONDS {
                return Err(Error("Slack request outside replay window".into()));
            }
            let signature = headers
                .get(constants::SLACK_SIGNATURE_HEADER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix(constants::SLACK_SIGNATURE_PREFIX))
                .ok_or_else(|| Error("Slack signature missing".into()))?;
            if signature.len() != 64 || !signature.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error("invalid Slack signature length".into()));
            }
            let bytes: Vec<u8> = (0..signature.len())
                .step_by(2)
                .map(|i| {
                    u8::from_str_radix(&signature[i..i + 2], 16)
                        .map_err(|_| Error("invalid Slack signature hex".into()))
                })
                .collect::<Result<_>>()?;
            let mut mac = Hmac::<Sha256>::new_from_slice(&self.secret)
                .map_err(|_| Error("Slack signature initialization failed".into()))?;
            mac.update(b"v0:");
            mac.update(timestamp.as_bytes());
            mac.update(b":");
            mac.update(body);
            mac.verify_slice(&bytes)
                .map_err(|_| Error("Slack signature mismatch".into()))
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signatures_cover_exact_body_and_reject_tampering_and_replay() {
        let verifier =
            SlackSigningVerifier::with_clock("fixture-secret", || 1_700_000_000).unwrap();
        let body = br#"{"type":"url_verification","challenge":"fixture"}"#;
        let mut mac = Hmac::<Sha256>::new_from_slice(b"fixture-secret").unwrap();
        mac.update(b"v0:1700000000:");
        mac.update(body);
        let hex: String = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut headers = HeaderMap::new();
        headers.insert(
            constants::SLACK_TIMESTAMP_HEADER,
            "1700000000".parse().unwrap(),
        );
        headers.insert(
            constants::SLACK_SIGNATURE_HEADER,
            format!("v0={hex}").parse().unwrap(),
        );
        assert!(verifier.verify(&headers, body).is_ok());
        assert!(verifier.verify(&headers, b"altered").is_err());
        headers.insert(
            constants::SLACK_TIMESTAMP_HEADER,
            "1600000000".parse().unwrap(),
        );
        assert!(verifier.verify(&headers, body).is_err());
        headers.insert(
            constants::SLACK_SIGNATURE_HEADER,
            "v0=invalid".parse().unwrap(),
        );
        assert!(verifier.verify(&headers, body).is_err());
    }
}
