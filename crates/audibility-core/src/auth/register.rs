use serde_json::{json, Value};

use super::locale::Locale;
use super::oauth::{OauthRequest, DEVICE_TYPE};
use crate::Error;

/// Result of a successful device registration — everything that must be
/// persisted. `adp_token` + `device_private_key` never expire.
#[derive(Debug, Clone)]
pub struct Registration {
    pub adp_token: String,
    pub device_private_key: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub website_cookies: Value,
    pub store_authentication_cookie: Value,
    pub device_info: Value,
    pub customer_info: Value,
}

/// Exchange the authorization code for device tokens.
/// `POST https://api.amazon.<domain>/auth/register`
pub async fn register_device(
    locale: &Locale,
    oauth: &OauthRequest,
    authorization_code: &str,
) -> crate::Result<Registration> {
    let body = json!({
        "requested_token_type": [
            "bearer", "mac_dms", "website_cookies", "store_authentication_cookie"
        ],
        "cookies": {"website_cookies": [], "domain": format!(".amazon.{}", locale.domain)},
        "registration_data": {
            "domain": "Device",
            "app_version": "3.56.2",
            "device_serial": oauth.serial,
            "device_type": DEVICE_TYPE,
            "device_name": "%FIRST_NAME%%FIRST_NAME_POSSESSIVE_STRING%%DUPE_STRATEGY_1ST%Audible for iPhone",
            "os_version": "15.0.0",
            "software_version": "35602678",
            "device_model": "iPhone",
            "app_name": "Audible"
        },
        "auth_data": {
            "client_id": oauth.client_id,
            "authorization_code": authorization_code,
            "code_verifier": oauth.code_verifier,
            "code_algorithm": "SHA-256",
            "client_domain": "DeviceLegacy"
        },
        "requested_extensions": ["device_info", "customer_info"]
    });

    let url = format!("{}/auth/register", locale.amazon_api_base());
    let resp = reqwest::Client::new().post(&url).json(&body).send().await?;
    let status = resp.status();
    let value: Value = resp.json().await?;

    if !status.is_success() {
        return Err(Error::Api {
            status: status.as_u16(),
            path: "/auth/register".into(),
            body: value.to_string(),
        });
    }

    let success = &value["response"]["success"];
    let tokens = &success["tokens"];
    let get = |v: &Value, what: &str| -> crate::Result<String> {
        v.as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::other(format!("registration response missing {what}")))
    };

    Ok(Registration {
        adp_token: get(&tokens["mac_dms"]["adp_token"], "mac_dms.adp_token")?,
        device_private_key: get(
            &tokens["mac_dms"]["device_private_key"],
            "mac_dms.device_private_key",
        )?,
        access_token: get(&tokens["bearer"]["access_token"], "bearer.access_token")?,
        refresh_token: get(&tokens["bearer"]["refresh_token"], "bearer.refresh_token")?,
        expires_in: tokens["bearer"]["expires_in"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .or_else(|| tokens["bearer"]["expires_in"].as_i64())
            .unwrap_or(3600),
        website_cookies: tokens["website_cookies"].clone(),
        store_authentication_cookie: tokens["store_authentication_cookie"].clone(),
        device_info: success["extensions"]["device_info"].clone(),
        customer_info: success["extensions"]["customer_info"].clone(),
    })
}

/// `POST /auth/deregister` — removes the virtual device from the Amazon
/// account's device list.
pub async fn deregister_device(locale: &Locale, access_token: &str) -> crate::Result<()> {
    let url = format!("{}/auth/deregister", locale.amazon_api_base());
    let resp = reqwest::Client::new()
        .post(&url)
        .header("x-amz-access-token", access_token)
        .json(&json!({"deregister_all_existing_accounts": false}))
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(Error::Api {
            status: status.as_u16(),
            path: "/auth/deregister".into(),
            body,
        });
    }
    Ok(())
}
