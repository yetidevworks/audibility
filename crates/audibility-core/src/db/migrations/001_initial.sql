CREATE TABLE books (
    asin            TEXT PRIMARY KEY,
    title           TEXT NOT NULL,
    subtitle        TEXT,
    authors         TEXT,   -- JSON array of names
    narrators       TEXT,   -- JSON array of names
    series_title    TEXT,
    series_sequence TEXT,   -- string on the wire: "1.5", "Book 3", "1-3"
    series_asin     TEXT,
    genres          TEXT,   -- comma-joined category ladder names
    runtime_length_min INTEGER,
    release_date    TEXT,   -- YYYY-MM-DD
    purchase_date   TEXT,   -- ISO timestamp
    date_added      TEXT,   -- ISO timestamp (library_status.date_added)
    percent_complete REAL NOT NULL DEFAULT 0,
    is_finished     INTEGER NOT NULL DEFAULT 0,
    rating          REAL,
    num_ratings     INTEGER,
    cover_url       TEXT,
    status          TEXT NOT NULL DEFAULT 'Active',  -- Active | Revoked
    raw_json        TEXT,
    first_seen_at   TEXT NOT NULL DEFAULT (datetime('now')),
    last_seen_at    TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_books_purchase_date ON books(purchase_date);
CREATE INDEX idx_books_release_date  ON books(release_date);
CREATE INDEX idx_books_series        ON books(series_title, series_sequence);
CREATE INDEX idx_books_percent       ON books(percent_complete);

-- New/upcoming releases found by the catalog poller that are not in the library.
CREATE TABLE watched_releases (
    asin            TEXT PRIMARY KEY,
    title           TEXT,
    author          TEXT,
    series_title    TEXT,
    series_sequence TEXT,
    release_date    TEXT,
    source          TEXT NOT NULL,  -- 'author:<name>' or 'series:<asin>'
    score           REAL NOT NULL DEFAULT 0,
    discovered_at   TEXT NOT NULL DEFAULT (datetime('now')),
    notified_at     TEXT,
    dismissed_at    TEXT
);

-- Every catalog ASIN ever observed, so "new" means new, not "first run".
CREATE TABLE seen_catalog (
    asin          TEXT PRIMARY KEY,
    first_seen_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE sync_runs (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    kind          TEXT NOT NULL,   -- 'library' | 'releases' | 'import'
    started_at    TEXT NOT NULL DEFAULT (datetime('now')),
    finished_at   TEXT,
    items_seen    INTEGER NOT NULL DEFAULT 0,
    items_changed INTEGER NOT NULL DEFAULT 0,
    error         TEXT
);
