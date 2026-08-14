use serde_json::Value;

use super::client::Client;
use super::models::LibraryItem;

/// Everything we want in one round trip; `percent_complete` also drags in the
/// full `product_attrs` set.
const RESPONSE_GROUPS: &str = "contributors,media,product_attrs,product_desc,product_extended_attrs,rating,series,relationships,categories,category_ladders,is_finished,percent_complete,provided_review,origin_asin";

const PAGE_SIZE: u32 = 1000;

/// Fetch the whole library (or everything purchased after `purchased_after`,
/// RFC3339). A 20-year library is typically 1-3 requests at 1000 items/page.
/// Each item comes back typed plus its raw JSON for the `raw_json` column.
pub async fn fetch_library(
    client: &Client,
    purchased_after: Option<&str>,
) -> crate::Result<Vec<(LibraryItem, Value)>> {
    let mut items = Vec::new();
    let mut page = 1u32;
    loop {
        let mut path = format!(
            "/1.0/library?num_results={PAGE_SIZE}&page={page}&response_groups={RESPONSE_GROUPS}&sort_by=-PurchaseDate"
        );
        if let Some(after) = purchased_after {
            path.push_str(&format!("&purchased_after={}", urlencode(after)));
        }
        let value = client.get_signed(&path).await?;
        let batch = parse_items(&value)?;
        let batch_len = batch.len();
        items.extend(batch);
        tracing::debug!(page, batch_len, total = items.len(), "library page fetched");
        if batch_len < PAGE_SIZE as usize {
            break;
        }
        page += 1;
    }
    Ok(items)
}

fn parse_items(value: &Value) -> crate::Result<Vec<(LibraryItem, Value)>> {
    let raw = value
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| crate::Error::other("library response has no items array"))?;
    // Deserialize per-item so one odd record (podcasts have unusual entries)
    // is skipped with a warning instead of failing the whole sync.
    let mut items = Vec::with_capacity(raw.len());
    for item in raw {
        match serde_json::from_value::<LibraryItem>(item.clone()) {
            Ok(parsed) => items.push((parsed, item.clone())),
            Err(e) => {
                let asin = item.get("asin").and_then(|a| a.as_str()).unwrap_or("?");
                tracing::warn!(asin, "skipping unparseable library item: {e}");
            }
        }
    }
    Ok(items)
}

fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}
