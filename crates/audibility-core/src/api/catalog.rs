use serde_json::Value;

use super::client::Client;
use super::models::CatalogProduct;

const RESPONSE_GROUPS: &str = "contributors,product_attrs,product_desc,series";

/// Newest titles for an author, newest first, including pre-orders. Public
/// endpoint — no auth needed.
///
/// Deliberately reads only the head of the result set: narrow catalog queries
/// stop returning rows around item ~200 regardless of the reported total, so
/// exhaustive pagination is both pointless and impolite.
pub async fn newest_by_author(
    client: &Client,
    author: &str,
    limit: u32,
) -> crate::Result<Vec<CatalogProduct>> {
    let path = format!(
        "/1.0/catalog/products?author={}&products_sort_by=-ReleaseDate&num_results={}&response_groups={}",
        urlencode(author),
        limit.min(50),
        RESPONSE_GROUPS
    );
    let value = client.get_public(&path).await?;
    Ok(parse_products(&value))
}

/// All titles related to a series ASIN via its relationships — the cleanest
/// way to enumerate a series, and not subject to the ~200-row search ceiling.
pub async fn series_titles(
    client: &Client,
    series_asin: &str,
) -> crate::Result<Vec<CatalogProduct>> {
    let path = format!(
        "/1.0/catalog/products/{series_asin}?response_groups=relationships,{RESPONSE_GROUPS}"
    );
    let value = client.get_public(&path).await?;

    // The series product's relationships array lists child ASINs; fetch each
    // child's details in one follow-up batch query.
    let child_asins: Vec<String> = value
        .pointer("/product/relationships")
        .and_then(Value::as_array)
        .map(|rels| {
            rels.iter()
                .filter(|r| r["relationship_to_product"] == "child")
                .filter_map(|r| r["asin"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();

    if child_asins.is_empty() {
        return Ok(Vec::new());
    }

    let mut products = Vec::new();
    // asins param caps around 50 per request.
    for chunk in child_asins.chunks(50) {
        let path = format!(
            "/1.0/catalog/products?asins={}&num_results=50&response_groups={}",
            chunk.join(","),
            RESPONSE_GROUPS
        );
        let value = client.get_public(&path).await?;
        products.extend(parse_products(&value));
    }
    Ok(products)
}

fn parse_products(value: &Value) -> Vec<CatalogProduct> {
    value
        .get("products")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| serde_json::from_value(p.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}
