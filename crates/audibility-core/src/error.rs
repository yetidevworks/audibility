use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("not logged in — run `audibility login` first, or `audibility import` an audible-cli export")]
    NotAuthenticated,

    #[error("auth file at {0} could not be parsed: {1}")]
    AuthFile(String, String),

    #[error("Audible API returned {status} for {path}: {body}")]
    Api {
        status: u16,
        path: String,
        body: String,
    },

    #[error("unsupported marketplace country code: {0}")]
    UnknownMarketplace(String),

    #[error(transparent)]
    Http(#[from] reqwest::Error),

    #[error(transparent)]
    Db(#[from] rusqlite::Error),

    #[error(transparent)]
    Migration(#[from] rusqlite_migration::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),

    #[error(transparent)]
    Rsa(#[from] rsa::Error),

    #[error(transparent)]
    Pkcs1(#[from] rsa::pkcs1::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Other(String),
}

impl Error {
    pub fn other(msg: impl Into<String>) -> Self {
        Error::Other(msg.into())
    }
}
