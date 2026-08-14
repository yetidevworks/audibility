//! Import from an audible-cli export: `audible library export -f json -o library.json`
//!
//! Keys match audible-cli's exporter; any missing key deserializes to None
//! because the exporter drops keys whose value is null.

use std::path::Path;

use rusqlite::Connection;
use serde::Deserialize;

use crate::db::books::{self, Book};

#[derive(Debug, Deserialize)]
struct AudibleCliRecord {
    asin: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    subtitle: Option<String>,
    /// Comma-joined names, e.g. "Brandon Sanderson, Janci Patterson"
    #[serde(default)]
    authors: Option<String>,
    #[serde(default)]
    narrators: Option<String>,
    #[serde(default)]
    series_title: Option<String>,
    #[serde(default)]
    series_sequence: Option<SequenceValue>,
    #[serde(default)]
    genres: Option<String>,
    #[serde(default)]
    runtime_length_min: Option<i64>,
    #[serde(default)]
    is_finished: Option<bool>,
    #[serde(default)]
    percent_complete: Option<f64>,
    #[serde(default)]
    rating: Option<RatingValue>,
    #[serde(default)]
    num_ratings: Option<i64>,
    #[serde(default)]
    date_added: Option<String>,
    #[serde(default)]
    release_date: Option<String>,
    #[serde(default)]
    cover_url: Option<String>,
    #[serde(default)]
    purchase_date: Option<String>,
}

/// audible-cli emits sequence sometimes as a number, sometimes a string.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum SequenceValue {
    Str(String),
    Num(f64),
}

impl SequenceValue {
    fn into_string(self) -> String {
        match self {
            SequenceValue::Str(s) => s,
            SequenceValue::Num(n) => {
                if n.fract() == 0.0 {
                    format!("{}", n as i64)
                } else {
                    format!("{n}")
                }
            }
        }
    }
}

/// Rating arrives as a display string like "4.5" or a number.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RatingValue {
    Num(f64),
    Str(String),
}

impl RatingValue {
    fn into_f64(self) -> Option<f64> {
        match self {
            RatingValue::Num(n) => Some(n),
            RatingValue::Str(s) => s.trim().parse().ok(),
        }
    }
}

fn split_names(joined: Option<String>) -> Vec<String> {
    joined
        .map(|s| {
            s.split(',')
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub struct ImportSummary {
    pub total: usize,
    pub changed: usize,
}

pub fn import_file(conn: &Connection, path: &Path) -> crate::Result<ImportSummary> {
    let raw = std::fs::read_to_string(path)?;
    let records: Vec<AudibleCliRecord> = serde_json::from_str(&raw)?;
    let total = records.len();
    let mut changed = 0;

    for rec in records {
        let book = Book {
            asin: rec.asin,
            title: rec.title.unwrap_or_else(|| "(untitled)".into()),
            subtitle: rec.subtitle,
            authors: split_names(rec.authors),
            narrators: split_names(rec.narrators),
            series_title: rec.series_title,
            series_sequence: rec.series_sequence.map(SequenceValue::into_string),
            series_asin: None,
            genres: rec.genres,
            runtime_length_min: rec.runtime_length_min,
            release_date: rec.release_date,
            purchase_date: rec.purchase_date,
            date_added: rec.date_added,
            percent_complete: rec.percent_complete.unwrap_or(0.0),
            is_finished: rec.is_finished.unwrap_or(false),
            rating: rec.rating.and_then(RatingValue::into_f64),
            num_ratings: rec.num_ratings,
            cover_url: rec.cover_url,
            status: "Active".into(),
        };
        if books::upsert(conn, &book, None)? {
            changed += 1;
        }
    }

    Ok(ImportSummary { total, changed })
}
