//! Library sync (authenticated) and new-release polling (public catalog).

use rusqlite::Connection;

use crate::api::models::CatalogProduct;
use crate::api::{catalog, library, Client};
use crate::db::books::{self, Book};
use crate::db::releases::{self, WatchedRelease};
use crate::score;

pub struct SyncSummary {
    pub items_seen: usize,
    pub items_changed: usize,
}

/// Pull the library and upsert every item. `full` refetches everything
/// (progress changes on already-owned books, so a periodic full pass is
/// needed); otherwise only titles purchased since the newest known purchase.
pub async fn sync_library(
    client: &Client,
    conn: &Connection,
    full: bool,
) -> crate::Result<SyncSummary> {
    let cursor = if full {
        None
    } else {
        books::latest_purchase_date(conn)?
    };
    let items = library::fetch_library(client, cursor.as_deref()).await?;

    let mut changed = 0;
    for (item, raw) in &items {
        let book = Book::from_library_item(item);
        let raw_json = serde_json::to_string(raw)?;
        if books::upsert(conn, &book, Some(&raw_json))? {
            changed += 1;
        }
    }

    record_run(
        conn,
        if full { "library_full" } else { "library" },
        items.len(),
        changed,
        None,
    )?;
    Ok(SyncSummary {
        items_seen: items.len(),
        items_changed: changed,
    })
}

/// True when the last full library sync is over seven days old (or never ran).
/// Incremental syncs miss progress changes on already-owned books, so callers
/// should promote to a full pass when this returns true.
pub fn full_sync_due(conn: &Connection) -> crate::Result<bool> {
    let last: Option<String> = conn.query_row(
        "SELECT max(finished_at) FROM sync_runs WHERE kind = 'library_full' AND error IS NULL",
        [],
        |r| r.get(0),
    )?;
    match last {
        None => Ok(true),
        // sync_runs timestamps are sqlite datetime('now'): UTC "YYYY-MM-DD HH:MM:SS"
        Some(ts) => {
            let cutoff = (chrono::Utc::now() - chrono::Duration::days(7))
                .format("%Y-%m-%d %H:%M:%S")
                .to_string();
            Ok(ts < cutoff)
        }
    }
}

/// How new a catalog title must be (or how far in the future) to count as a
/// fresh release rather than backlist noise on the first poll.
const RELEASE_WINDOW_DAYS: i64 = 30;
/// Only poll authors/series scoring at least this much.
const MIN_INTEREST: f64 = 2.0;
/// Politeness delay between catalog requests.
const POLL_DELAY_MS: u64 = 300;
/// Skip translated editions; the catalog floods author queries with them.
/// TODO: derive from the library's dominant language instead of hardcoding.
const RELEASE_LANGUAGE: &str = "english";

pub struct ReleaseSummary {
    pub sources_polled: usize,
    pub new_releases: Vec<WatchedRelease>,
}

/// Poll the public catalog for new titles by every watched author and series.
pub async fn check_releases(client: &Client, conn: &Connection) -> crate::Result<ReleaseSummary> {
    let all_books = books::list_all(conn)?;
    let interest = score::compute(&all_books);
    let authors = score::watched_authors(&interest, MIN_INTEREST);
    let series = score::watched_series(&interest, MIN_INTEREST);

    let cutoff = (chrono::Utc::now() - chrono::Duration::days(RELEASE_WINDOW_DAYS))
        .format("%Y-%m-%d")
        .to_string();

    let mut new_releases = Vec::new();
    let mut sources = 0;

    for (author, author_score) in &authors {
        sources += 1;
        match catalog::newest_by_author(client, author, 50).await {
            Ok(products) => {
                collect_new(
                    conn,
                    &products,
                    &format!("author:{author}"),
                    *author_score,
                    &cutoff,
                    &mut new_releases,
                )?;
            }
            Err(e) => tracing::warn!("catalog poll failed for author {author}: {e}"),
        }
        tokio::time::sleep(std::time::Duration::from_millis(POLL_DELAY_MS)).await;
    }

    for (title, asin, series_score) in &series {
        let Some(series_asin) = asin else { continue };
        sources += 1;
        match catalog::series_titles(client, series_asin).await {
            Ok(products) => {
                collect_new(
                    conn,
                    &products,
                    &format!("series:{series_asin}"),
                    *series_score,
                    &cutoff,
                    &mut new_releases,
                )?;
            }
            Err(e) => tracing::warn!("catalog poll failed for series {title}: {e}"),
        }
        tokio::time::sleep(std::time::Duration::from_millis(POLL_DELAY_MS)).await;
    }

    record_run(conn, "releases", sources, new_releases.len(), None)?;
    Ok(ReleaseSummary {
        sources_polled: sources,
        new_releases,
    })
}

fn collect_new(
    conn: &Connection,
    products: &[CatalogProduct],
    source: &str,
    source_score: f64,
    cutoff: &str,
    out: &mut Vec<WatchedRelease>,
) -> crate::Result<()> {
    for product in products {
        // Never seen before, not owned, and recent or upcoming.
        let owned: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM books WHERE asin = ?1)",
            [&product.asin],
            |r| r.get(0),
        )?;
        let first_time = releases::mark_seen(conn, &product.asin)?;
        if owned || !first_time {
            continue;
        }
        let recent = product
            .release_date
            .as_deref()
            .map(|d| d >= cutoff)
            .unwrap_or(false);
        if !recent {
            continue;
        }
        if let Some(lang) = &product.language {
            if !lang.eq_ignore_ascii_case(RELEASE_LANGUAGE) {
                continue;
            }
        }
        let first_series = product.series.as_ref().and_then(|s| s.first());
        let rel = WatchedRelease {
            asin: product.asin.clone(),
            title: product.title.clone(),
            author: product.authors.as_ref().map(|a| {
                a.iter()
                    .map(|p| p.name.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            }),
            series_title: first_series.map(|s| s.title.clone()),
            series_sequence: first_series.and_then(|s| s.sequence.clone()),
            release_date: product.release_date.clone(),
            source: source.to_string(),
            score: source_score,
            discovered_at: String::new(), // set by the DB default
            notified_at: None,
            dismissed_at: None,
        };
        if releases::insert_release(conn, &rel)? {
            out.push(rel);
        }
    }
    Ok(())
}

fn record_run(
    conn: &Connection,
    kind: &str,
    seen: usize,
    changed: usize,
    error: Option<&str>,
) -> crate::Result<()> {
    conn.execute(
        "INSERT INTO sync_runs (kind, finished_at, items_seen, items_changed, error)
         VALUES (?1, datetime('now'), ?2, ?3, ?4)",
        rusqlite::params![kind, seen as i64, changed as i64, error],
    )?;
    Ok(())
}
