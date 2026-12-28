use std::{convert::Infallible, time::Duration};

use futures_util::stream;
use serde::Serialize;

use crate::{
    Error, PowerAction, Result,
    encode::{encode_uri_component, query_string},
    models::{
        ClientServer, ClientUser, FileObject, GenericList, List, Object, ResourceStats, SignedUrl, WebSocketToken,
        WebSocketTokenResponse,
    },
    rest::{Rest, check_status},
};

const UPLOAD_CHUNK_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct ClientOptions {
    pub url: String,
    pub token: String,
    pub user_agent: Option<String>,
    pub timeout: Duration,
}

impl ClientOptions {
    pub fn new(url: impl Into<String>, token: impl Into<String>) -> Self {
        Self { url: url.into(), token: token.into(), user_agent: None, timeout: Duration::from_secs(30) }
    }

    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }
}

#[derive(Debug, Clone)]
pub struct Client {
    url: String,
    rest: Rest,
    upload_http: reqwest::Client,
}

impl Client {
    pub fn new(options: ClientOptions) -> Result<Self> {
        if options.url.ends_with("/api") {
            return Err(Error::Config("options.url must be the base URL. It cannot ends with /api".into()));
        }

        let builder = |timeout: Option<Duration>| {
            let mut b = reqwest::Client::builder();
            if let Some(ua) = &options.user_agent {
                b = b.user_agent(ua.clone());
            }
            if let Some(timeout) = timeout {
                b = b.timeout(timeout);
            }
            b.build()
        };

        Ok(Self {
            rest: Rest::new(builder(Some(options.timeout))?, &options.url, options.token),
            upload_http: builder(None)?,
            url: options.url,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub(crate) fn token(&self) -> &str {
        self.rest.token()
    }

    pub fn account(&self) -> Account<'_> {
        Account(self)
    }

    pub fn servers(&self) -> Servers<'_> {
        Servers(self)
    }

    pub fn files(&self) -> Files<'_> {
        Files(self)
    }
}

pub struct Account<'a>(&'a Client);

impl Account<'_> {
    pub async fn get(&self) -> Result<ClientUser> {
        Ok(self.0.rest.get::<Object<_>>("client/account").await?.attributes)
    }
}

pub struct Servers<'a>(&'a Client);

impl Servers<'_> {
    pub async fn list(&self) -> Result<Vec<ClientServer>> {
        let first: List<ClientServer> = self.0.rest.get("client").await?;
        let total_pages = first.meta.map_or(1, |meta| meta.pagination.total_pages);

        let mut servers = first.data;
        for page in 2..=total_pages {
            let list: List<ClientServer> = self.0.rest.get(&format!("client?page={page}")).await?;
            servers.extend(list.data);
        }
        Ok(servers.into_iter().map(|server| server.attributes).collect())
    }

    pub async fn get(&self, server_id: &str) -> Result<ClientServer> {
        Ok(self.0.rest.get::<Object<_>>(&format!("client/servers/{server_id}")).await?.attributes)
    }

    pub async fn resource_usage(&self, server_id: &str) -> Result<ResourceStats> {
        Ok(self.0.rest.get::<Object<_>>(&format!("client/servers/{server_id}/resources")).await?.attributes)
    }

    pub async fn websocket_token(&self, server_id: &str) -> Result<WebSocketToken> {
        let response: WebSocketTokenResponse =
            self.0.rest.get(&format!("client/servers/{server_id}/websocket")).await?;
        Ok(response.data)
    }

    /// Runs a command in the console, which fails if the server is offline
    pub async fn send_command(&self, server_id: &str, command: &str) -> Result<()> {
        #[derive(Serialize)]
        struct Body<'a> {
            command: &'a str,
        }

        self.0
            .rest
            .post_no_content(
                &format!("client/servers/{server_id}/command"),
                &Body { command },
                "Failed to send the command",
            )
            .await
    }

    pub async fn send_power_action(&self, server_id: &str, signal: PowerAction) -> Result<()> {
        #[derive(Serialize)]
        struct Body {
            signal: PowerAction,
        }

        self.0
            .rest
            .post_no_content(
                &format!("client/servers/{server_id}/power"),
                &Body { signal },
                "Failed to send power action",
            )
            .await
    }
}

pub struct Files<'a>(&'a Client);

impl Files<'_> {
    pub async fn list(&self, server_id: &str, directory: &str) -> Result<Vec<String>> {
        // The panel decodes the directory twice
        let directory = (directory != "/").then(|| encode_uri_component(directory));
        let params = query_string(&[("directory", directory)]);
        let list: GenericList<FileObject> =
            self.0.rest.get(&format!("client/servers/{server_id}/files/list{params}")).await?;
        Ok(list.data.into_iter().filter_map(|file| file.attributes.name).collect())
    }

    pub async fn delete(&self, server_id: &str, root: &str, files: &[String]) -> Result<()> {
        #[derive(Serialize)]
        struct Body<'a> {
            root: &'a str,
            files: &'a [String],
        }

        self.0
            .rest
            .post_no_content(
                &format!("client/servers/{server_id}/files/delete"),
                &Body { root, files },
                "Failed to delete files",
            )
            .await
    }

    pub async fn decompress(&self, server_id: &str, root: &str, file: &str) -> Result<()> {
        #[derive(Serialize)]
        struct Body<'a> {
            root: &'a str,
            file: &'a str,
        }

        self.0
            .rest
            .post_no_content(
                &format!("client/servers/{server_id}/files/decompress"),
                &Body { root, file },
                "Failed to decompress a file",
            )
            .await
    }

    async fn upload_url(&self, server_id: &str, directory: &str) -> Result<String> {
        let params = query_string(&[("directory", Some(encode_uri_component(directory)))]);
        let signed: Object<SignedUrl> =
            self.0.rest.get(&format!("client/servers/{server_id}/files/upload{params}")).await?;
        Ok(signed.attributes.url)
    }

    /// `on_progress` receives the bytes handed to the connection, and the size of the file
    pub async fn upload(
        &self,
        server_id: &str,
        directory: &str,
        file_name: impl Into<String>,
        content_type: &str,
        content: Vec<u8>,
        on_progress: impl Fn(u64, u64) + Send + Sync + 'static,
    ) -> Result<()> {
        let signed_url = self.upload_url(server_id, directory).await?;

        let total = content.len();
        // Lazy so each chunk is only read once the connection is ready for it
        let chunks = (0..total).step_by(UPLOAD_CHUNK_SIZE).map(move |start| {
            let end = total.min(start + UPLOAD_CHUNK_SIZE);
            on_progress(end as u64, total as u64);
            Ok::<_, Infallible>(content[start..end].to_vec())
        });
        let body = reqwest::Body::wrap_stream(stream::iter(chunks));

        // With the length, so the request has a Content-Length instead of being chunked
        let part = reqwest::multipart::Part::stream_with_length(body, total as u64)
            .file_name(file_name.into())
            .mime_str(content_type)
            .map_err(Error::Request)?;
        let form = reqwest::multipart::Form::new().part("files", part);

        let response = self
            .0
            .upload_http
            .post(&signed_url)
            .bearer_auth(self.0.token())
            .header(reqwest::header::ACCEPT, "application/json")
            .multipart(form)
            .send()
            .await?;

        check_status(response, &signed_url)?;
        Ok(())
    }
}
