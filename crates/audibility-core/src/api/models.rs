use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A person entry in `authors[]` / `narrators[]`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub name: String,
    #[serde(default)]
    pub asin: Option<String>,
}

/// An entry in `series[]`. `sequence` is a string on the wire — real values
/// include "1.5", "Book 3", and "1-3".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesRef {
    #[serde(default)]
    pub asin: Option<String>,
    pub title: String,
    #[serde(default)]
    pub sequence: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RatingDistribution {
    #[serde(default)]
    pub average_rating: Option<f64>,
    #[serde(default)]
    pub num_ratings: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rating {
    #[serde(default)]
    pub overall_distribution: RatingDistribution,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryStatus {
    #[serde(default)]
    pub date_added: Option<String>,
    #[serde(default)]
    pub is_pending: Option<bool>,
    #[serde(default)]
    pub is_preordered: Option<bool>,
}

/// One item from `GET /1.0/library`. Every field is optional in practice —
/// presence depends on the requested response_groups, and even then the API
/// omits nulls freely.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub asin: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub authors: Option<Vec<Person>>,
    #[serde(default)]
    pub narrators: Option<Vec<Person>>,
    #[serde(default)]
    pub series: Option<Vec<SeriesRef>>,
    #[serde(default)]
    pub runtime_length_min: Option<i64>,
    /// `YYYY-MM-DD`
    #[serde(default)]
    pub release_date: Option<String>,
    /// Full ISO timestamp, present without any response_groups.
    #[serde(default)]
    pub purchase_date: Option<String>,
    #[serde(default)]
    pub percent_complete: Option<f64>,
    #[serde(default)]
    pub is_finished: Option<bool>,
    #[serde(default)]
    pub rating: Option<Rating>,
    #[serde(default)]
    pub library_status: Option<LibraryStatus>,
    #[serde(default)]
    pub product_images: Option<Value>,
    #[serde(default)]
    pub category_ladders: Option<Value>,
    #[serde(default)]
    pub publisher_name: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    /// `Active` or `Revoked` (returned titles).
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub content_type: Option<String>,
}

/// One item from `GET /1.0/catalog/products`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogProduct {
    pub asin: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub authors: Option<Vec<Person>>,
    #[serde(default)]
    pub narrators: Option<Vec<Person>>,
    #[serde(default)]
    pub series: Option<Vec<SeriesRef>>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub runtime_length_min: Option<i64>,
    #[serde(default)]
    pub merchandising_summary: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
}
