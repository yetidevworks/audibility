//! TUI configuration, `config.toml` in the data dir. Written with a commented
//! default on first run so the options are discoverable.

use audibility_core::db::books::Book;
use audibility_core::paths;
use ratatui::layout::Constraint;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Title,
    Author,
    Narrator,
    Series,
    Length,
    Percent,
    Rating,
    NumRatings,
    Purchased,
    Released,
    Added,
    Genres,
    Asin,
    /// Badge: count of pending new releases for this book's author/series.
    /// Rendered by the table (needs release data, not just the book row).
    New,
}

pub const ALL_COLUMNS: &[(&str, Column)] = &[
    ("title", Column::Title),
    ("author", Column::Author),
    ("narrator", Column::Narrator),
    ("series", Column::Series),
    ("length", Column::Length),
    ("percent", Column::Percent),
    ("rating", Column::Rating),
    ("num_ratings", Column::NumRatings),
    ("purchased", Column::Purchased),
    ("released", Column::Released),
    ("added", Column::Added),
    ("genres", Column::Genres),
    ("asin", Column::Asin),
    ("new", Column::New),
];

impl Column {
    fn from_name(name: &str) -> Option<Self> {
        ALL_COLUMNS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| *c)
    }

    pub fn header(self) -> &'static str {
        match self {
            Column::Title => "Title",
            Column::Author => "Author",
            Column::Narrator => "Narrator",
            Column::Series => "Series",
            Column::Length => "Len",
            Column::Percent => "Done",
            Column::Rating => "Rating",
            Column::NumRatings => "#Rates",
            Column::Purchased => "Purchased",
            Column::Released => "Released",
            Column::Added => "Added",
            Column::Genres => "Genres",
            Column::Asin => "ASIN",
            Column::New => "New",
        }
    }

    pub fn constraint(self) -> Constraint {
        match self {
            Column::Title => Constraint::Min(28),
            Column::Author | Column::Narrator => Constraint::Length(20),
            Column::Series => Constraint::Length(24),
            Column::Length => Constraint::Length(7),
            Column::Percent => Constraint::Length(5),
            Column::Rating => Constraint::Length(6),
            Column::NumRatings => Constraint::Length(7),
            Column::Purchased | Column::Released | Column::Added => Constraint::Length(10),
            Column::Genres => Constraint::Length(24),
            Column::Asin => Constraint::Length(12),
            Column::New => Constraint::Length(4),
        }
    }

    pub fn value(self, book: &Book) -> String {
        match self {
            Column::Title => book.title.clone(),
            Column::Author => book.authors.first().cloned().unwrap_or_default(),
            Column::Narrator => book.narrators.first().cloned().unwrap_or_default(),
            Column::Series => match (&book.series_title, &book.series_sequence) {
                (Some(t), Some(s)) => format!("{t} #{s}"),
                (Some(t), None) => t.clone(),
                _ => String::new(),
            },
            Column::Length => match book.runtime_length_min {
                Some(m) if m > 0 => format!("{}h{:02}m", m / 60, m % 60),
                _ => String::new(),
            },
            Column::Percent => format!("{:>4.0}%", book.percent_complete),
            Column::Rating => book.rating.map(|r| format!("{r:.1}★")).unwrap_or_default(),
            Column::NumRatings => book.num_ratings.map(|n| n.to_string()).unwrap_or_default(),
            Column::Purchased => short_date(book.purchase_date.as_deref()),
            Column::Released => display_date(book.release_date.as_deref()),
            Column::Added => short_date(book.date_added.as_deref()),
            Column::Genres => book.genres.clone().unwrap_or_default(),
            Column::Asin => book.asin.clone(),
            Column::New => String::new(), // filled in by the table renderer
        }
    }
}

pub fn short_date(iso: Option<&str>) -> String {
    iso.map(|d| d.chars().take(10).collect())
        .unwrap_or_default()
}

/// Release date for display. Audible marks unannounced entries with a
/// far-future placeholder (2200-01-01); show those as TBA.
pub fn display_date(iso: Option<&str>) -> String {
    match iso {
        Some(d) if d >= "2100" => "TBA".to_string(),
        other => short_date(other),
    }
}

fn default_column_names() -> Vec<String> {
    [
        "new",
        "title",
        "author",
        "series",
        "length",
        "percent",
        "rating",
        "purchased",
        "released",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    #[serde(default = "default_column_names")]
    columns: Vec<String>,
    /// Sort name, optionally "-" prefixed for descending, e.g. "-new_releases".
    #[serde(default)]
    default_sort: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub columns: Vec<Column>,
    pub default_sort: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            columns: default_column_names()
                .iter()
                .filter_map(|n| Column::from_name(n))
                .collect(),
            default_sort: None,
        }
    }
}

const DEFAULT_CONFIG: &str = r#"# Audibility configuration
#
# columns shown in the library table, in order. Available:
#   title, author, narrator, series, length, percent, rating, num_ratings,
#   purchased, released, added, genres, asin,
#   new (badge: pending release count for the book's author/series)
columns = ["new", "title", "author", "series", "length", "percent", "rating", "purchased", "released"]

# default sort for the library table; prefix "-" for descending. One of:
#   purchased, title, author, series, length, percent, rating, new_releases, released
default_sort = "-purchased"
"#;

pub fn load() -> Config {
    let path = paths::data_dir().join("config.toml");
    if !path.exists() {
        // Best-effort; a read-only data dir just means defaults.
        std::fs::write(&path, DEFAULT_CONFIG).ok();
        return Config::default();
    }
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(_) => return Config::default(),
    };
    match toml::from_str::<RawConfig>(&raw) {
        Ok(parsed) => {
            let columns: Vec<Column> = parsed
                .columns
                .iter()
                .filter_map(|name| {
                    let col = Column::from_name(name);
                    if col.is_none() {
                        eprintln!("config.toml: unknown column {name:?} ignored");
                    }
                    col
                })
                .collect();
            if columns.is_empty() {
                Config {
                    default_sort: parsed.default_sort,
                    ..Config::default()
                }
            } else {
                Config {
                    columns,
                    default_sort: parsed.default_sort,
                }
            }
        }
        Err(e) => {
            eprintln!("config.toml is invalid ({e}); using defaults");
            Config::default()
        }
    }
}
