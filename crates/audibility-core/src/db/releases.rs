use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchedRelease {
    pub asin: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub series_title: Option<String>,
    pub series_sequence: Option<String>,
    pub release_date: Option<String>,
    pub source: String,
    pub score: f64,
    pub discovered_at: String,
    pub notified_at: Option<String>,
    pub dismissed_at: Option<String>,
}

impl WatchedRelease {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(WatchedRelease {
            asin: row.get("asin")?,
            title: row.get("title")?,
            author: row.get("author")?,
            series_title: row.get("series_title")?,
            series_sequence: row.get("series_sequence")?,
            release_date: row.get("release_date")?,
            source: row.get("source")?,
            score: row.get("score")?,
            discovered_at: row.get("discovered_at")?,
            notified_at: row.get("notified_at")?,
            dismissed_at: row.get("dismissed_at")?,
        })
    }
}

/// Record a catalog ASIN as seen. Returns true the first time.
pub fn mark_seen(conn: &Connection, asin: &str) -> crate::Result<bool> {
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO seen_catalog (asin) VALUES (?1)",
        params![asin],
    )?;
    Ok(inserted > 0)
}

pub fn insert_release(conn: &Connection, rel: &WatchedRelease) -> crate::Result<bool> {
    let inserted = conn.execute(
        r#"
        INSERT OR IGNORE INTO watched_releases
            (asin, title, author, series_title, series_sequence, release_date, source, score)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
        "#,
        params![
            rel.asin,
            rel.title,
            rel.author,
            rel.series_title,
            rel.series_sequence,
            rel.release_date,
            rel.source,
            rel.score,
        ],
    )?;
    Ok(inserted > 0)
}

/// Active (not dismissed) releases, best score first.
pub fn list_active(conn: &Connection) -> crate::Result<Vec<WatchedRelease>> {
    let mut stmt = conn.prepare(
        "SELECT * FROM watched_releases WHERE dismissed_at IS NULL
         ORDER BY score DESC, release_date DESC",
    )?;
    let rels = stmt
        .query_map([], WatchedRelease::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rels)
}

/// Releases discovered but never announced (for `sync --quiet` notifications).
pub fn list_unnotified(conn: &Connection) -> crate::Result<Vec<WatchedRelease>> {
    let mut stmt = conn.prepare(
        "SELECT * FROM watched_releases
         WHERE notified_at IS NULL AND dismissed_at IS NULL
         ORDER BY score DESC",
    )?;
    let rels = stmt
        .query_map([], WatchedRelease::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rels)
}

pub fn mark_notified(conn: &Connection, asin: &str) -> crate::Result<()> {
    conn.execute(
        "UPDATE watched_releases SET notified_at = datetime('now') WHERE asin = ?1",
        params![asin],
    )?;
    Ok(())
}

pub fn dismiss(conn: &Connection, asin: &str) -> crate::Result<()> {
    conn.execute(
        "UPDATE watched_releases SET dismissed_at = datetime('now') WHERE asin = ?1",
        params![asin],
    )?;
    Ok(())
}
