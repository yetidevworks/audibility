//! Device registration and request signing for the internal Audible API.
//!
//! Flow: build an Amazon OAuth URL ([`oauth`]), let the user log in with a real
//! browser and paste back the `/ap/maplanding` redirect, exchange the
//! authorization code for device tokens ([`register`]), then sign every API
//! request with the returned RSA key ([`signing`]). Signing credentials never
//! expire, so there is no token-refresh machinery.

pub mod authfile;
pub mod locale;
pub mod oauth;
pub mod register;
pub mod signing;

pub use authfile::AuthFile;
pub use locale::Locale;
