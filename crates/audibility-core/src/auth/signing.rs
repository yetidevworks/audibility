use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::{Pkcs1v15Sign, RsaPrivateKey};
use sha2::{Digest, Sha256};

/// The three `x-adp-*` headers Audible's API expects on a signed request.
pub struct AdpHeaders {
    pub token: String,
    pub alg: &'static str,
    pub signature: String,
}

/// ADP request signing, as used by the official iOS app. Signs
/// `METHOD\npath?query\ndate\nbody\nadp_token` with RSA-SHA256 (PKCS#1 v1.5).
/// Works on all unrestricted endpoints and never expires.
pub fn sign_request(
    method: &str,
    path_and_query: &str,
    body: &str,
    adp_token: &str,
    device_private_key_pem: &str,
) -> crate::Result<AdpHeaders> {
    // Matches the reference implementations' timestamp: RFC3339 with a literal
    // trailing Z appended; the server only needs header and signature to agree.
    let date = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.6fZ")
        .to_string();
    let data = format!("{method}\n{path_and_query}\n{date}\n{body}\n{adp_token}");

    let key = RsaPrivateKey::from_pkcs1_pem(device_private_key_pem)?;
    let hashed = Sha256::digest(data.as_bytes());
    let signature = key.sign(Pkcs1v15Sign::new::<Sha256>(), &hashed)?;

    Ok(AdpHeaders {
        token: adp_token.to_string(),
        alg: "SHA256withRSA:1.0",
        signature: format!("{}:{}", B64.encode(signature), date),
    })
}
