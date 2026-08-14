use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

use crate::api::models::LibraryItem;

/// A book row as stored locally. Flattened from the API model: authors and
/// narrators are kept as JSON name arrays, only the first series is promoted
/// to columns (the rest stay in raw_json).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub asin: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub authors: Vec<String>,
    pub narrators: Vec<String>,
    pub series_title: Option<String>,
    pub series_sequence: Option<String>,
    pub series_asin: Option<String>,
    pub genres: Option<String>,
    pub runtime_length_min: Option<i64>,
    pub release_date: Option<String>,
    pub purchase_date: Option<String>,
    pub date_added: Option<String>,
    pub percent_complete: f64,
    pub is_finished: bool,
    pub rating: Option<f64>,
    pub num_ratings: Option<i64>,
    pub cover_url: Option<String>,
    pub status: String,
}

impl Book {
    pub fn from_library_item(item: &LibraryItem) -> Self {
        let names = |people: &Option<Vec<crate::api::models::Person>>| -> Vec<String> {
            people
                .as_ref()
                .map(|p| p.iter().map(|x| x.name.clone()).collect())
                .unwrap_or_default()
        };
        let first_series = item.series.as_ref().and_then(|s| s.first());
        let cover_url = item
            .product_images
            .as_ref()
            .and_then(|imgs| imgs.get("500"))
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        let genres = item.category_ladders.as_ref().map(|ladders| {
            let mut names: Vec<String> = Vec::new();
            if let Some(arr) = ladders.as_array() {
                for entry in arr {
                    if let Some(ladder) = entry.get("ladder").and_then(|l| l.as_array()) {
                        for rung in ladder {
                            if let Some(name) = rung.get("name").and_then(|n| n.as_str()) {
                                if !names.iter().any(|n| n == name) {
                                    names.push(name.to_string());
                                }
                            }
                        }
                    }
                }
            }
            names.join(", ")
        });

        Book {
            asin: item.asin.clone(),
            title: item.title.clone().unwrap_or_else(|| "(untitled)".into()),
            subtitle: item.subtitle.clone(),
            authors: names(&item.authors),
            narrators: names(&item.narrators),
            series_title: first_series.map(|s| s.title.clone()),
            series_sequence: first_series.and_then(|s| s.sequence.clone()),
            series_asin: first_series.and_then(|s| s.asin.clone()),
            genres,
            runtime_length_min: item.runtime_length_min,
            release_date: item.release_date.clone(),
            purchase_date: item.purchase_date.clone(),
            date_added: item
                .library_status
                .as_ref()
                .and_then(|ls| ls.date_added.clone()),
            percent_complete: item.percent_complete.unwrap_or(0.0),
            is_finished: item.is_finished.unwrap_or(false),
            rating: item
                .rating
                .as_ref()
                .and_then(|r| r.overall_distribution.average_rating),
            num_ratings: item
                .rating
                .as_ref()
                .and_then(|r| r.overall_distribution.num_ratings),
            cover_url,
            status: item.status.clone().unwrap_or_else(|| "Active".into()),
        }
    }

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        let authors: String = row.get("authors")?;
        let narrators: String = row.get("narrators")?;
        Ok(Book {
            asin: row.get("asin")?,
            title: row.get("title")?,
            subtitle: row.get("subtitle")?,
            authors: serde_json::from_str(&authors).unwrap_or_default(),
            narrators: serde_json::from_str(&narrators).unwrap_or_default(),
            series_title: row.get("series_title")?,
            series_sequence: row.get("series_sequence")?,
            series_asin: row.get("series_asin")?,
            genres: row.get("genres")?,
            runtime_length_min: row.get("runtime_length_min")?,
            release_date: row.get("release_date")?,
            purchase_date: row.get("purchase_date")?,
            date_added: row.get("date_added")?,
            percent_complete: row.get("percent_complete")?,
            is_finished: row.get("is_finished")?,
            rating: row.get("rating")?,
            num_ratings: row.get("num_ratings")?,
            cover_url: row.get("cover_url")?,
            status: row.get("status")?,
        })
    }
}

/// Insert or update one book. Returns true if the row was inserted or any
/// tracked column changed — the "items_changed" counter for sync runs.
pub fn upsert(conn: &Connection, book: &Book, raw_json: Option<&str>) -> crate::Result<bool> {
    let changed = conn.execute(
        r#"
        INSERT INTO books (
            asin, title, subtitle, authors, narrators,
            series_title, series_sequence, series_asin, genres,
            runtime_length_min, release_date, purchase_date, date_added,
            percent_complete, is_finished, rating, num_ratings,
            cover_url, status, raw_json
        )
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)
        ON CONFLICT(asin) DO UPDATE SET
            title = excluded.title,
            subtitle = excluded.subtitle,
            authors = excluded.authors,
            narrators = excluded.narrators,
            series_title = excluded.series_title,
            series_sequence = excluded.series_sequence,
            series_asin = excluded.series_asin,
            genres = excluded.genres,
            runtime_length_min = excluded.runtime_length_min,
            release_date = excluded.release_date,
            purchase_date = excluded.purchase_date,
            date_added = excluded.date_added,
            percent_complete = excluded.percent_complete,
            is_finished = excluded.is_finished,
            rating = excluded.rating,
            num_ratings = excluded.num_ratings,
            cover_url = excluded.cover_url,
            status = excluded.status,
            raw_json = coalesce(excluded.raw_json, raw_json),
            last_seen_at = datetime('now')
        WHERE
            excluded.title IS NOT title
            OR excluded.percent_complete IS NOT percent_complete
            OR excluded.is_finished IS NOT is_finished
            OR excluded.status IS NOT status
            OR excluded.series_title IS NOT series_title
            OR excluded.series_sequence IS NOT series_sequence
            OR excluded.rating IS NOT rating
        "#,
        params![
            book.asin,
            book.title,
            book.subtitle,
            serde_json::to_string(&book.authors)?,
            serde_json::to_string(&book.narrators)?,
            book.series_title,
            book.series_sequence,
            book.series_asin,
            book.genres,
            book.runtime_length_min,
            book.release_date,
            book.purchase_date,
            book.date_added,
            book.percent_complete,
            book.is_finished,
            book.rating,
            book.num_ratings,
            book.cover_url,
            book.status,
            raw_json,
        ],
    )?;
    Ok(changed > 0)
}

pub fn list_all(conn: &Connection) -> crate::Result<Vec<Book>> {
    let mut stmt =
        conn.prepare("SELECT * FROM books WHERE status = 'Active' ORDER BY purchase_date DESC")?;
    let books = stmt
        .query_map([], Book::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(books)
}

pub fn count(conn: &Connection) -> crate::Result<i64> {
    Ok(conn.query_row("SELECT count(*) FROM books", [], |r| r.get(0))?)
}

/// Most recent purchase timestamp, used as the `purchased_after` cursor.
pub fn latest_purchase_date(conn: &Connection) -> crate::Result<Option<String>> {
    Ok(
        conn.query_row("SELECT max(purchase_date) FROM books", [], |r| {
            r.get::<_, Option<String>>(0)
        })?,
    )
}
