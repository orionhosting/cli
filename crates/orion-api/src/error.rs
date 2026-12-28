pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Failed to fetch Orion API: {reason} ({status})")]
    Status { status: u16, reason: String },

    #[error(transparent)]
    Request(#[from] reqwest::Error),
}

impl Error {
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Status { status, .. } => Some(*status),
            Error::Request(err) => err.status().map(|s| s.as_u16()),
        }
    }
}
