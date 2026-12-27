use std::time::Duration;

use reqwest::{
    StatusCode,
    header::{AUTHORIZATION, USER_AGENT},
};
use serde::de::DeserializeOwned;

use crate::{CliTelemetry, Error, Result, User};

pub const DEFAULT_API_URL: &str = "https://api.orionhost.xyz";

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

const USER_PATH: &str = "/cli/user";
const CLI_TELEMETRY_PATH: &str = "/telemetry/cli";

#[derive(Debug, Clone)]
pub struct OrionApiOptions {
    pub base_url: String,
    pub token: Option<String>,
    pub user_agent: String,
    pub timeout: Duration,
}

impl OrionApiOptions {
    pub fn new(user_agent: impl Into<String>) -> Self {
        Self {
            base_url: DEFAULT_API_URL.to_string(),
            token: None,
            user_agent: user_agent.into(),
            timeout: DEFAULT_TIMEOUT,
        }
    }

    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    pub fn token(mut self, token: Option<String>) -> Self {
        self.token = token;
        self
    }
}

#[derive(Debug, Clone)]
pub struct OrionApi {
    http: reqwest::Client,
    base_url: String,
    token: Option<String>,
    user_agent: String,
}

impl OrionApi {
    pub fn new(options: OrionApiOptions) -> Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder().timeout(options.timeout).build()?,
            base_url: options.base_url.trim_end_matches('/').to_string(),
            token: options.token,
            user_agent: options.user_agent,
        })
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        debug_assert!(path.starts_with('/'), "path must start with /");

        let mut request =
            self.http.request(method, format!("{}/api{}", self.base_url, path)).header(USER_AGENT, &self.user_agent);
        if let Some(token) = &self.token {
            // No Bearer prefix here, unlike the panel
            request = request.header(AUTHORIZATION, token);
        }
        request
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response> {
        let response = request.send().await?;
        let status = response.status();
        if status != StatusCode::OK {
            return Err(Error::Status {
                status: status.as_u16(),
                reason: status.canonical_reason().unwrap_or("").to_string(),
            });
        }
        Ok(response)
    }

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        Ok(self.send(self.request(reqwest::Method::GET, path)).await?.json().await?)
    }

    pub async fn user(&self) -> Result<User> {
        self.get_json(USER_PATH).await
    }

    pub async fn send_cli_telemetry(&self, payload: &CliTelemetry) -> Result<()> {
        self.send(self.request(reqwest::Method::POST, CLI_TELEMETRY_PATH).json(payload)).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path},
    };

    use super::*;

    fn api(server: &MockServer) -> OrionApi {
        OrionApi::new(OrionApiOptions::new("orion-cli/test").base_url(server.uri()).token(Some("pacc_secret".into())))
            .unwrap()
    }

    #[tokio::test]
    async fn fetches_the_user_with_a_raw_authorization_header() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/cli/user"))
            .and(header("authorization", "pacc_secret"))
            .and(header("user-agent", "orion-cli/test"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "u1", "discord_id": "123", "credits": 42,
                "referral_code": "ABC", "referral_usage": 1, "referral_gains": 2
            })))
            .mount(&server)
            .await;

        let user = api(&server).user().await.unwrap();
        assert_eq!(user.credits, 42);
        assert_eq!(user.discord_id, "123");
    }

    #[tokio::test]
    async fn non_200_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/telemetry/cli"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        let payload = CliTelemetry {
            ver: "0.5.0".into(),
            nodever: "0.0.0".into(),
            os: "linux".into(),
            ci: false,
            cmd: "status".into(),
            opts: vec![],
        };
        let err = api(&server).send_cli_telemetry(&payload).await.unwrap_err();
        assert_eq!(err.status(), Some(204));
    }
}
