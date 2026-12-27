use reqwest::{Method, Response};
use serde::{Serialize, de::DeserializeOwned};

use crate::{Error, Result};

#[derive(Debug, Clone)]
pub(crate) struct Rest {
    http: reqwest::Client,
    api_url: String,
    token: String,
}

impl Rest {
    pub(crate) fn new(http: reqwest::Client, url: &str, token: String) -> Self {
        Self { http, api_url: format!("{}/api", url.trim_end_matches('/')), token }
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    pub(crate) async fn request<B: Serialize + ?Sized>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
    ) -> Result<Response> {
        let mut request = self
            .http
            .request(method, format!("{}/{}", self.api_url, path))
            .bearer_auth(&self.token)
            .header(reqwest::header::ACCEPT, "application/json");

        if let Some(body) = body {
            request = request.json(body);
        }

        let response = request.send().await?;
        check_status(response, &format!("/{path}"))
    }

    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let response = self.request(Method::GET, path, None::<&()>).await?;
        Ok(serde_json::from_slice(&response.bytes().await?)?)
    }

    pub(crate) async fn raw_post<B: Serialize + ?Sized>(&self, path: &str, body: &B) -> Result<Response> {
        self.request(Method::POST, path, Some(body)).await
    }

    pub(crate) async fn post_no_content<B: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &B,
        failure: &str,
    ) -> Result<()> {
        let response = self.raw_post(path, body).await?;
        if response.status().as_u16() != 204 {
            return Err(Error::Api {
                status: response.status().as_u16(),
                message: format!("{failure}, the API did not return a 204"),
            });
        }
        Ok(())
    }
}

pub(crate) fn check_status(response: Response, what: &str) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    Err(Error::Api {
        status: status.as_u16(),
        message: format!("Failed to fetch {what}: {} ({})", status.canonical_reason().unwrap_or(""), status.as_u16()),
    })
}
