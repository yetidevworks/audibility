use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;

use super::locale::Locale;

/// Everything generated for one login attempt that must survive until the
/// register call: PKCE verifier, device serial, and derived client id.
#[derive(Debug, Clone)]
pub struct OauthRequest {
    pub url: String,
    pub code_verifier: String,
    pub serial: String,
    pub client_id: String,
}

/// Device type of the Audible iOS app; registrations must present as it.
pub const DEVICE_TYPE: &str = "A2CZJZGLK2JJVM";

fn build_serial() -> String {
    Uuid::new_v4().simple().to_string().to_uppercase()
}

fn build_client_id(serial: &str) -> String {
    hex::encode(format!("{serial}#{DEVICE_TYPE}").as_bytes())
}

fn build_code_verifier() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn code_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Build the Amazon sign-in URL the user opens in a real browser. After login
/// Amazon redirects to `/ap/maplanding` with `openid.oa2.authorization_code`
/// in the query string; the user pastes that final URL back to us.
pub fn build_oauth_request(locale: &Locale) -> OauthRequest {
    let serial = build_serial();
    let client_id = build_client_id(&serial);
    let code_verifier = build_code_verifier();
    let challenge = code_challenge(&code_verifier);

    let base = locale.amazon_base();
    let return_to = format!("{base}/ap/maplanding");
    let assoc_handle = format!("amzn_audible_ios_{}", locale.country_code);

    let mut url = Url::parse(&format!("{base}/ap/signin")).expect("static url");
    url.query_pairs_mut()
        .append_pair("openid.oa2.response_type", "code")
        .append_pair("openid.oa2.code_challenge_method", "S256")
        .append_pair("openid.oa2.code_challenge", &challenge)
        .append_pair("openid.return_to", &return_to)
        .append_pair("openid.assoc_handle", &assoc_handle)
        .append_pair(
            "openid.identity",
            "http://specs.openid.net/auth/2.0/identifier_select",
        )
        .append_pair("pageId", "amzn_audible_ios")
        .append_pair("accountStatusPolicy", "P1")
        .append_pair(
            "openid.claimed_id",
            "http://specs.openid.net/auth/2.0/identifier_select",
        )
        .append_pair("openid.mode", "checkid_setup")
        .append_pair("openid.ns.oa2", "http://www.amazon.com/ap/ext/oauth/2")
        .append_pair("openid.oa2.client_id", &format!("device:{client_id}"))
        .append_pair(
            "openid.ns.pape",
            "http://specs.openid.net/extensions/pape/1.0",
        )
        .append_pair("marketPlaceId", locale.marketplace_id)
        .append_pair("openid.oa2.scope", "device_auth_access")
        .append_pair("forceMobileLayout", "true")
        .append_pair("openid.ns", "http://specs.openid.net/auth/2.0")
        .append_pair("openid.pape.max_auth_age", "0");

    OauthRequest {
        url: url.to_string(),
        code_verifier,
        serial,
        client_id,
    }
}

/// Pull `openid.oa2.authorization_code` out of the pasted maplanding URL.
pub fn extract_authorization_code(maplanding_url: &str) -> crate::Result<String> {
    let url = Url::parse(maplanding_url.trim())
        .map_err(|e| crate::Error::other(format!("could not parse pasted URL: {e}")))?;
    url.query_pairs()
        .find(|(k, _)| k == "openid.oa2.authorization_code")
        .map(|(_, v)| v.into_owned())
        .ok_or_else(|| {
            crate::Error::other(
                "pasted URL has no openid.oa2.authorization_code parameter — paste the final URL you land on after signing in (it will contain /ap/maplanding)",
            )
        })
}

mod hex {
    pub fn encode(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}
