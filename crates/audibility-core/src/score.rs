//! Interest scoring — the reason this tool exists.
//!
//! Authors and series are weighted by actual listening behavior: books you
//! finished (or nearly finished — Audible often leaves a book at 90-something
//! percent when the epilogue is a preview of the next one) count strongly for;
//! books you abandoned below half count against; books you bought and never
//! started count for nothing but are tracked separately as "forgotten".

use std::collections::HashMap;

use crate::db::books::Book;

/// A book counts as finished at >= this percent even without the flag.
pub const FINISHED_THRESHOLD: f64 = 90.0;
/// Started but stopped below this percent = abandoned.
pub const ABANDONED_THRESHOLD: f64 = 50.0;

const WEIGHT_FINISHED: f64 = 1.0;
const WEIGHT_ABANDONED: f64 = -0.75;
/// Got past halfway but didn't finish — mildly positive.
const WEIGHT_PARTIAL: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Finished,
    Partial,
    Abandoned,
    Unstarted,
}

pub fn verdict(book: &Book) -> Verdict {
    if book.is_finished || book.percent_complete >= FINISHED_THRESHOLD {
        Verdict::Finished
    } else if book.percent_complete <= 0.0 {
        Verdict::Unstarted
    } else if book.percent_complete < ABANDONED_THRESHOLD {
        Verdict::Abandoned
    } else {
        Verdict::Partial
    }
}

fn weight(v: Verdict) -> f64 {
    match v {
        Verdict::Finished => WEIGHT_FINISHED,
        Verdict::Partial => WEIGHT_PARTIAL,
        Verdict::Abandoned => WEIGHT_ABANDONED,
        Verdict::Unstarted => 0.0,
    }
}

#[derive(Debug, Clone, Default)]
pub struct Interest {
    pub score: f64,
    pub finished: u32,
    pub abandoned: u32,
    pub unstarted: u32,
    pub total: u32,
}

impl Interest {
    fn add(&mut self, v: Verdict) {
        self.score += weight(v);
        self.total += 1;
        match v {
            Verdict::Finished => self.finished += 1,
            Verdict::Abandoned => self.abandoned += 1,
            Verdict::Unstarted => self.unstarted += 1,
            Verdict::Partial => {}
        }
    }
}

#[derive(Debug, Default)]
pub struct InterestMap {
    pub by_author: HashMap<String, Interest>,
    /// Keyed by series title; the value also remembers the series ASIN when known.
    pub by_series: HashMap<String, (Option<String>, Interest)>,
}

pub fn compute(books: &[Book]) -> InterestMap {
    let mut map = InterestMap::default();
    for book in books {
        let v = verdict(book);
        for author in &book.authors {
            map.by_author.entry(author.clone()).or_default().add(v);
        }
        if let Some(series) = &book.series_title {
            let entry = map
                .by_series
                .entry(series.clone())
                .or_insert_with(|| (book.series_asin.clone(), Interest::default()));
            if entry.0.is_none() {
                entry.0 = book.series_asin.clone();
            }
            entry.1.add(v);
        }
    }
    map
}

/// Authors worth polling for new releases, best first.
pub fn watched_authors(map: &InterestMap, min_score: f64) -> Vec<(String, f64)> {
    let mut authors: Vec<(String, f64)> = map
        .by_author
        .iter()
        .filter(|(_, i)| i.score >= min_score)
        .map(|(name, i)| (name.clone(), i.score))
        .collect();
    authors.sort_by(|a, b| b.1.total_cmp(&a.1));
    authors
}

/// Series worth polling, best first: (title, series_asin, score).
pub fn watched_series(map: &InterestMap, min_score: f64) -> Vec<(String, Option<String>, f64)> {
    let mut series: Vec<(String, Option<String>, f64)> = map
        .by_series
        .iter()
        .filter(|(_, (_, i))| i.score >= min_score)
        .map(|(title, (asin, i))| (title.clone(), asin.clone(), i.score))
        .collect();
    series.sort_by(|a, b| b.2.total_cmp(&a.2));
    series
}

/// Books bought, never started, and older than `min_age_days` — drowned in
/// the library. Sorted oldest purchase first.
pub fn forgotten(books: &[Book], min_age_days: i64) -> Vec<&Book> {
    let cutoff = chrono::Utc::now() - chrono::Duration::days(min_age_days);
    let cutoff = cutoff.format("%Y-%m-%d").to_string();
    let mut result: Vec<&Book> = books
        .iter()
        .filter(|b| verdict(b) == Verdict::Unstarted)
        .filter(|b| {
            b.purchase_date
                .as_deref()
                .map(|d| d < cutoff.as_str())
                .unwrap_or(false)
        })
        .collect();
    result.sort_by(|a, b| a.purchase_date.cmp(&b.purchase_date));
    result
}
