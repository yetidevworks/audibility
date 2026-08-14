use serde_json::Value;

use crate::auth::{signing, AuthFile, Locale};
use crate::Error;

/// Audible API client. With an [`AuthFile`] it signs requests (required for
/// `/1.0/library` and anything personal); without one it can still hit the
/// public catalog endpoints.
pub struct Client {
    http: reqwest::Client,
    locale: Locale,
    auth: Option<AuthFile>,
}

impl Client {
    pub fn new(locale: Locale, auth: Option<AuthFile>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("Audible/3.56.2 CFNetwork/1240.0.4 Darwin/20.6.0")
            .build()
            .expect("reqwest client");
        Client { http, locale, auth }
    }

    pub fn anonymous(locale: Locale) -> Self {
        Self::new(locale, None)
    }

    pub fn locale(&self) -> &Locale {
        &self.locale
    }

    pub fn is_authenticated(&self) -> bool {
        self.auth.is_some()
    }

    pub fn auth(&self) -> Option<&AuthFile> {
        self.auth.as_ref()
    }

    /// GET a signed request. `path_and_query` must start with `/` and include
    /// the query string, since the signature covers it verbatim.
    pub async fn get_signed(&self, path_and_query: &str) -> crate::Result<Value> {
        let auth = self.auth.as_ref().ok_or(Error::NotAuthenticated)?;
        let url = format!("{}{}", self.locale.api_base(), path_and_query);
        let headers = signing::sign_request(
            "GET",
            path_and_query,
            "",
            &auth.adp_token,
            &auth.device_private_key,
        )?;

        let resp = self
            .http
            .get(&url)
            .header("x-adp-token", headers.token)
            .header("x-adp-alg", headers.alg)
            .header("x-adp-signature", headers.signature)
            .send()
            .await?;
        self.read_json(path_and_query, resp).await
    }

    /// GET an unauthenticated (public catalog) request.
    pub async fn get_public(&self, path_and_query: &str) -> crate::Result<Value> {
        let url = format!("{}{}", self.locale.api_base(), path_and_query);
        let resp = self.http.get(&url).send().await?;
        self.read_json(path_and_query, resp).await
    }

    async fn read_json(&self, path: &str, resp: reqwest::Response) -> crate::Result<Value> {
        let status = resp.status();
        // Pagination reads this; capture before consuming the body.
        let total_count = resp
            .headers()
            .get("total-count")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        let body = resp.text().await?;
        if !status.is_success() {
            return Err(Error::Api {
                status: status.as_u16(),
                path: path.to_string(),
                body,
            });
        }
        let mut value: Value = serde_json::from_str(&body)?;
        if let (Some(count), Some(obj)) = (total_count, value.as_object_mut()) {
            obj.insert("total_count_header".into(), count.into());
        }
        Ok(value)
    }
}
