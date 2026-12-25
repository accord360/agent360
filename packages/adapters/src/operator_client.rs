//! Use a trusted origin and one authenticated command per call. Redirects are disabled.
use agent360_application::operator::{Failure, Reply, Request};
pub struct Client {
    endpoint: reqwest::Url,
    client: reqwest::Client,
}
impl Client {
    pub fn new(origin: &str) -> Result<Self, Failure> {
        let url = reqwest::Url::parse(origin).map_err(|_| Failure::Invalid)?;
        if !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
            || !(url.scheme() == "https"
                || url.scheme() == "http"
                    && matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost")))
        {
            return Err(Failure::Invalid);
        }
        Ok(Self {
            endpoint: url.join("/v1/operator").map_err(|_| Failure::Invalid)?,
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .map_err(|_| Failure::Unavailable)?,
        })
    }
    pub async fn send(&self, token: &str, request: &Request) -> Result<Reply, Failure> {
        let response = self
            .client
            .post(self.endpoint.clone())
            .bearer_auth(token)
            .json(request)
            .send()
            .await
            .map_err(|_| Failure::Unavailable)?;
        if !response.status().is_success() {
            return Err(response
                .json::<Failure>()
                .await
                .unwrap_or(Failure::Unavailable));
        }
        let reply: Reply = response.json().await.map_err(|_| Failure::Unavailable)?;
        if reply.run != request.run || reply.version != request.version {
            return Err(Failure::Invalid);
        }
        Ok(reply)
    }
}
