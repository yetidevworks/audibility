pub mod api;
pub mod auth;
pub mod db;
pub mod error;
pub mod import;
pub mod paths;
pub mod score;
pub mod sync;

pub use error::Error;

pub type Result<T> = std::result::Result<T, Error>;
