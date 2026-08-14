use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::register::Registration;
use crate::Error;

/// Auth file in the mkb79 interchange format, readable by audible-cli and
/// Libation, so one device registration serves every tool.
/// Only unencrypted files are supported; run `audible quickstart` with
/// encryption disabled if importing from audible-cli.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthFile {
    pub website_cookies: Value,
    pub adp_token: String,
    pub access_token: String,
    pub refresh_token: String,
    pub device_private_key: String,
    #[serde(default)]
    pub store_authentication_cookie: Value,
    #[serde(default)]
    pub device_info: Value,
    #[serde(default)]
    pub customer_info: Value,
    /// Unix timestamp when `access_token` expires. Irrelevant for signed
    /// requests, kept for interchange compatibility.
    #[serde(default)]
    pub expires: f64,
    pub locale_code: String,
    #[serde(default)]
    pub with_username: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_bytes: Option<String>,
}

impl AuthFile {
    pub fn from_registration(reg: &Registration, locale_code: &str) -> Self {
        let expires = chrono::Utc::now().timestamp() as f64 + reg.expires_in as f64;
        AuthFile {
            website_cookies: reg.website_cookies.clone(),
            adp_token: reg.adp_token.clone(),
            access_token: reg.access_token.clone(),
            refresh_token: reg.refresh_token.clone(),
            device_private_key: reg.device_private_key.clone(),
            store_authentication_cookie: reg.store_authentication_cookie.clone(),
            device_info: reg.device_info.clone(),
            customer_info: reg.customer_info.clone(),
            expires,
            locale_code: locale_code.to_string(),
            with_username: false,
            activation_bytes: None,
        }
    }

    pub fn load(path: &Path) -> crate::Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        if raw.starts_with('$') {
            return Err(Error::AuthFile(
                path.display().to_string(),
                "file is encrypted (audible-cli AES format); re-export it unencrypted".into(),
            ));
        }
        serde_json::from_str(&raw)
            .map_err(|e| Error::AuthFile(path.display().to_string(), e.to_string()))
    }

    pub fn save(&self, path: &Path) -> crate::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        // Owner-only: this file grants full account access.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}
