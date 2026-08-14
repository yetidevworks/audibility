use crate::Error;

/// Audible marketplace, keyed by country code.
#[derive(Debug, Clone)]
pub struct Locale {
    pub country_code: &'static str,
    /// Domain suffix shared by amazon/audible, e.g. `com`, `co.uk`.
    pub domain: &'static str,
    pub marketplace_id: &'static str,
}

const LOCALES: &[Locale] = &[
    Locale {
        country_code: "us",
        domain: "com",
        marketplace_id: "AF2M0KC94RCEA",
    },
    Locale {
        country_code: "ca",
        domain: "ca",
        marketplace_id: "A2CQZ5RBY40XE",
    },
    Locale {
        country_code: "uk",
        domain: "co.uk",
        marketplace_id: "A2I9A3Q2GNFNGQ",
    },
    Locale {
        country_code: "au",
        domain: "com.au",
        marketplace_id: "AN7EY7DTAW63G",
    },
    Locale {
        country_code: "fr",
        domain: "fr",
        marketplace_id: "A2728XDNODOQ8T",
    },
    Locale {
        country_code: "de",
        domain: "de",
        marketplace_id: "AN7V1F1VY261K",
    },
    Locale {
        country_code: "jp",
        domain: "co.jp",
        marketplace_id: "A1QAP3MOU4173J",
    },
    Locale {
        country_code: "it",
        domain: "it",
        marketplace_id: "A2N7FU2W2BU2ZC",
    },
    Locale {
        country_code: "in",
        domain: "in",
        marketplace_id: "AJO3FBRUE6J4S",
    },
    Locale {
        country_code: "es",
        domain: "es",
        marketplace_id: "ALMIKO4SZCSAR",
    },
    Locale {
        country_code: "br",
        domain: "com.br",
        marketplace_id: "A10J1VAYUDTYRN",
    },
];

impl Locale {
    pub fn from_country_code(cc: &str) -> crate::Result<Self> {
        LOCALES
            .iter()
            .find(|l| l.country_code == cc)
            .cloned()
            .ok_or_else(|| Error::UnknownMarketplace(cc.to_string()))
    }

    pub fn api_base(&self) -> String {
        format!("https://api.audible.{}", self.domain)
    }

    pub fn amazon_api_base(&self) -> String {
        format!("https://api.amazon.{}", self.domain)
    }

    pub fn amazon_base(&self) -> String {
        format!("https://www.amazon.{}", self.domain)
    }
}
