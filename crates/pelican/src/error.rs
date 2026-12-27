pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{message}")]
    Api { status: u16, message: String },

    #[error("{0}")]
    Request(#[from] reqwest::Error),

    #[error("failed to parse the API response: {0}")]
    Parse(#[from] serde_json::Error),

    #[error("{0}")]
    WebSocket(String),

    #[error("{0}")]
    Config(String),
}

impl Error {
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Api { status, .. } => Some(*status),
            Error::Request(err) => err.status().map(|s| s.as_u16()),
            _ => None,
        }
    }
}
