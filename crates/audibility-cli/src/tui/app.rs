use std::collections::HashMap;

use audibility_core::api::models::CatalogProduct;
use audibility_core::api::{catalog, Client};
use audibility_core::auth::Locale;
use audibility_core::db::books::Book;
use audibility_core::db::releases::WatchedRelease;
use audibility_core::score::{self, Verdict};
use crossterm::event::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::DefaultTerminal;

use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Library,
    Releases,
    Forgotten,
}

impl Tab {
    pub fn next(self) -> Self {
        match self {
            Tab::Library => Tab::Releases,
            Tab::Releases => Tab::Forgotten,
            Tab::Forgotten => Tab::Library,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Tab::Library => "Library",
            Tab::Releases => "New Releases",
            Tab::Forgotten => "Forgotten",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Tab::Library => 0,
            Tab::Releases => 1,
            Tab::Forgotten => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    PurchaseDate,
    Title,
    Author,
    Series,
    Length,
    Percent,
    Rating,
    NewReleases,
    ReleaseDate,
}

impl SortKey {
    pub fn next(self) -> Self {
        use SortKey::*;
        match self {
            PurchaseDate => Title,
            Title => Author,
            Author => Series,
            Series => Length,
            Length => Percent,
            Percent => Rating,
            Rating => NewReleases,
            NewReleases => ReleaseDate,
            ReleaseDate => PurchaseDate,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::PurchaseDate => "purchased",
            SortKey::Title => "title",
            SortKey::Author => "author",
            SortKey::Series => "series",
            SortKey::Length => "length",
            SortKey::Percent => "percent",
            SortKey::Rating => "rating",
            SortKey::NewReleases => "new releases",
            SortKey::ReleaseDate => "released",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "purchased" => Some(SortKey::PurchaseDate),
            "title" => Some(SortKey::Title),
            "author" => Some(SortKey::Author),
            "series" => Some(SortKey::Series),
            "length" => Some(SortKey::Length),
            "percent" => Some(SortKey::Percent),
            "rating" => Some(SortKey::Rating),
            "new_releases" | "new-releases" | "new" => Some(SortKey::NewReleases),
            "released" => Some(SortKey::ReleaseDate),
            _ => None,
        }
    }
}

/// One entry in the series popup: the full series from the catalog merged
/// with ownership and progress from the library.
pub struct SeriesItem {
    pub asin: String,
    pub title: String,
    pub sequence: Option<String>,
    pub release_date: Option<String>,
    pub owned: bool,
    pub percent: Option<f64>,
}

pub struct SeriesView {
    pub series_title: String,
    pub items: Vec<SeriesItem>,
    pub sel: usize,
    /// False when the catalog was unreachable and only owned books are shown.
    pub from_catalog: bool,
}

pub struct App {
    pub books: Vec<Book>,
    pub releases: Vec<WatchedRelease>,
    pub tab: Tab,
    pub sort_key: SortKey,
    pub sort_desc: bool,
    /// Indexes into `books` for the current tab's filtered + sorted view.
    pub view: Vec<usize>,
    pub selected: usize,
    pub offset: usize,
    pub filter: String,
    pub filtering: bool,
    pub show_detail: bool,
    pub locale: Locale,
    pub config: Config,
    /// Open popup listing releases (indexes into `releases`) for the selected book.
    pub release_popup: Option<Vec<usize>>,
    pub release_sel: usize,
    /// Pending-release count per book, aligned with `books`.
    pub release_counts: Vec<usize>,
    pub series_popup: Option<SeriesView>,
    /// One-shot feedback line (e.g. why a key did nothing); cleared on next key.
    pub status_msg: Option<String>,
    /// Where the table was last rendered, for mapping mouse clicks to rows.
    pub table_area: Option<Rect>,
    series_cache: HashMap<String, Vec<CatalogProduct>>,
    last_click: Option<(std::time::Instant, usize)>,
    quit: bool,
}

impl App {
    pub fn new(
        books: Vec<Book>,
        releases: Vec<WatchedRelease>,
        locale: Locale,
        config: Config,
    ) -> Self {
        let mut app = App {
            books,
            releases,
            tab: Tab::Library,
            sort_key: SortKey::PurchaseDate,
            sort_desc: true,
            view: Vec::new(),
            selected: 0,
            offset: 0,
            filter: String::new(),
            filtering: false,
            show_detail: false,
            locale,
            config,
            release_popup: None,
            release_sel: 0,
            release_counts: Vec::new(),
            series_popup: None,
            status_msg: None,
            table_area: None,
            series_cache: HashMap::new(),
            last_click: None,
            quit: false,
        };
        if let Some(spec) = app.config.default_sort.clone() {
            let (name, desc) = spec
                .strip_prefix('-')
                .map(|n| (n, true))
                .unwrap_or((spec.as_str(), false));
            match SortKey::from_name(name) {
                Some(key) => {
                    app.sort_key = key;
                    app.sort_desc = desc;
                }
                None => eprintln!("config.toml: unknown default_sort {spec:?} ignored"),
            }
        }
        app.release_counts = app
            .books
            .iter()
            .map(|b| app.releases_for_book(b).len())
            .collect();
        app.rebuild_view();
        app
    }

    pub fn product_url(&self, asin: &str) -> String {
        format!("https://www.audible.{}/pd/{}", self.locale.domain, asin)
    }

    /// Full series for the selected book: catalog children (cached per
    /// session) merged with library ownership/progress, in reading order.
    fn open_series_view(&mut self) {
        if self.tab == Tab::Releases {
            return;
        }
        let (book_title, series_title, series_asin) = match self.selected_book() {
            Some(b) => (
                b.title.clone(),
                b.series_title.clone(),
                b.series_asin.clone(),
            ),
            None => return,
        };
        let Some(series_title) = series_title else {
            let pending = self
                .view
                .get(self.selected)
                .and_then(|&i| self.release_counts.get(i))
                .copied();
            self.status_msg = Some(match pending {
                Some(n) if n > 0 => format!(
                    "\"{book_title}\" is not part of a series — its ●{n} badge is author releases, press n"
                ),
                _ => format!("\"{book_title}\" is not part of a series"),
            });
            return;
        };

        // Fetch before building lookups; both need `self`.
        let products = series_asin
            .as_ref()
            .map(|sasin| self.fetch_series(sasin.clone()))
            .unwrap_or_default();

        // Ownership lookups: by ASIN across the library, and by title within
        // this series (catalog and library ASINs occasionally differ).
        let by_asin: HashMap<String, f64> = self
            .books
            .iter()
            .map(|b| (b.asin.clone(), b.percent_complete))
            .collect();
        let by_title: HashMap<String, f64> = self
            .books
            .iter()
            .filter(|b| b.series_title.as_deref() == Some(series_title.as_str()))
            .map(|b| (b.title.to_lowercase(), b.percent_complete))
            .collect();

        let mut items: Vec<SeriesItem> = Vec::new();
        let mut from_catalog = false;
        if let Some(sasin) = &series_asin {
            if !products.is_empty() {
                from_catalog = true;
                items = products
                    .iter()
                    .map(|p| {
                        let sequence = p.series.as_ref().and_then(|ss| {
                            ss.iter()
                                .find(|s| {
                                    s.asin.as_deref() == Some(sasin.as_str())
                                        || s.title.eq_ignore_ascii_case(&series_title)
                                })
                                .and_then(|s| s.sequence.clone())
                        });
                        let title = p.title.clone().unwrap_or_else(|| p.asin.clone());
                        let percent = by_asin
                            .get(p.asin.as_str())
                            .or_else(|| by_title.get(&title.to_lowercase()))
                            .copied();
                        SeriesItem {
                            asin: p.asin.clone(),
                            title,
                            sequence,
                            release_date: p.release_date.clone(),
                            owned: percent.is_some(),
                            percent,
                        }
                    })
                    .collect();
            }
        }
        if items.is_empty() {
            // Offline / no series ASIN: owned books in this series only.
            items = self
                .books
                .iter()
                .filter(|b| b.series_title.as_deref() == Some(series_title.as_str()))
                .map(|b| SeriesItem {
                    asin: b.asin.clone(),
                    title: b.title.clone(),
                    sequence: b.series_sequence.clone(),
                    release_date: b.release_date.clone(),
                    owned: true,
                    percent: Some(b.percent_complete),
                })
                .collect();
        }
        // Reading order; ties (same position) earliest-release first, so the
        // dedup below keeps the original edition.
        items.sort_by(|a, b| {
            seq_value(a.sequence.as_deref())
                .partial_cmp(&seq_value(b.sequence.as_deref()))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.release_date.cmp(&b.release_date))
        });

        // The catalog lists every edition of a book as a series child (e.g.
        // different narrators per region). Collapse to one entry per
        // position+title, preferring the edition actually owned.
        let mut seen: HashMap<(u64, String), usize> = HashMap::new();
        let mut deduped: Vec<SeriesItem> = Vec::new();
        for item in items {
            let key = (
                seq_value(item.sequence.as_deref()).to_bits(),
                item.title.to_lowercase(),
            );
            match seen.get(&key) {
                Some(&idx) => {
                    if item.owned && !deduped[idx].owned {
                        deduped[idx] = item;
                    }
                }
                None => {
                    seen.insert(key, deduped.len());
                    deduped.push(item);
                }
            }
        }
        let items = deduped;

        self.show_detail = false;
        self.series_popup = Some(SeriesView {
            series_title,
            items,
            sel: 0,
            from_catalog,
        });
    }

    fn fetch_series(&mut self, series_asin: String) -> Vec<CatalogProduct> {
        if let Some(cached) = self.series_cache.get(&series_asin) {
            return cached.clone();
        }
        let client = Client::anonymous(self.locale.clone());
        let products = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .and_then(|rt| {
                rt.block_on(catalog::series_titles(&client, &series_asin))
                    .ok()
            })
            .unwrap_or_default();
        self.series_cache.insert(series_asin, products.clone());
        products
    }

    /// Pending releases matching a book's author(s) or series, as indexes
    /// into `releases`. Author match is substring-based because catalog
    /// author strings are joined lists ("Matt Dinniman, Chloé Atangana").
    pub fn releases_for_book(&self, book: &Book) -> Vec<usize> {
        self.releases
            .iter()
            .enumerate()
            .filter(|(_, rel)| {
                let author_match = rel.author.as_deref().is_some_and(|rel_author| {
                    let rel_author = rel_author.to_lowercase();
                    book.authors
                        .iter()
                        .any(|a| rel_author.contains(&a.to_lowercase()))
                });
                let series_match = match (&rel.series_title, &book.series_title) {
                    (Some(r), Some(b)) => r.eq_ignore_ascii_case(b),
                    _ => false,
                };
                author_match || series_match
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Open the selected book's (or release's) Audible page in the browser.
    fn open_selected(&self) {
        let asin = match self.tab {
            Tab::Releases => self.releases.get(self.selected).map(|r| r.asin.clone()),
            _ => self.selected_book().map(|b| b.asin.clone()),
        };
        if let Some(asin) = asin {
            let _ = webbrowser::open(&self.product_url(&asin));
        }
    }

    pub fn run(&mut self, mut terminal: DefaultTerminal) -> anyhow::Result<()> {
        while !self.quit {
            terminal.draw(|frame| super::draw::draw(frame, self))?;
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    self.handle_key(key.code, key.modifiers);
                }
                Event::Mouse(mouse) => self.handle_mouse(mouse),
                _ => {}
            }
        }
        Ok(())
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        // Popups and the filter prompt stay keyboard-driven.
        let popup_open = self.filtering
            || self.show_detail
            || self.release_popup.is_some()
            || self.series_popup.is_some();
        match mouse.kind {
            MouseEventKind::ScrollDown if !popup_open => self.move_selection(3),
            MouseEventKind::ScrollUp if !popup_open => self.move_selection(-3),
            MouseEventKind::Down(MouseButton::Left) if !popup_open => {
                let Some(area) = self.table_area else { return };
                // Rows start under the top border and the header line.
                let first_row_y = area.y + 2;
                let inside_x = mouse.column > area.x && mouse.column < area.x + area.width - 1;
                let inside_y = mouse.row >= first_row_y && mouse.row < area.y + area.height - 1;
                if !inside_x || !inside_y {
                    return;
                }
                let idx = self.offset + (mouse.row - first_row_y) as usize;
                if idx >= self.len() {
                    return;
                }
                self.status_msg = None;
                let now = std::time::Instant::now();
                let is_double = self.last_click.take().is_some_and(|(at, row)| {
                    row == idx && now.duration_since(at).as_millis() < 450
                });
                self.selected = idx;
                if is_double {
                    match self.tab {
                        Tab::Releases => self.open_selected(),
                        _ => self.show_detail = true,
                    }
                } else {
                    self.last_click = Some((now, idx));
                }
            }
            _ => {}
        }
    }

    fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        self.status_msg = None;
        if self.filtering {
            match code {
                KeyCode::Esc => {
                    self.filter.clear();
                    self.filtering = false;
                    self.rebuild_view();
                }
                KeyCode::Enter => self.filtering = false,
                KeyCode::Backspace => {
                    self.filter.pop();
                    self.rebuild_view();
                }
                KeyCode::Char(c) => {
                    self.filter.push(c);
                    self.rebuild_view();
                }
                _ => {}
            }
            return;
        }

        if let Some(view) = &mut self.series_popup {
            match code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('S') => {
                    self.series_popup = None;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if view.sel + 1 < view.items.len() {
                        view.sel += 1;
                    }
                }
                KeyCode::Up | KeyCode::Char('k') => view.sel = view.sel.saturating_sub(1),
                KeyCode::Char('o') | KeyCode::Enter => {
                    if let Some(item) = view.items.get(view.sel) {
                        let url = format!(
                            "https://www.audible.{}/pd/{}",
                            self.locale.domain, item.asin
                        );
                        let _ = webbrowser::open(&url);
                    }
                }
                _ => {}
            }
            return;
        }

        if let Some(matches) = &self.release_popup {
            let len = matches.len();
            match code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('n') => {
                    self.release_popup = None;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.release_sel + 1 < len {
                        self.release_sel += 1;
                    }
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.release_sel = self.release_sel.saturating_sub(1);
                }
                KeyCode::Char('o') | KeyCode::Enter => {
                    if let Some(&rel_idx) = matches.get(self.release_sel) {
                        let url = self.product_url(&self.releases[rel_idx].asin);
                        let _ = webbrowser::open(&url);
                    }
                }
                _ => {}
            }
            return;
        }

        if self.show_detail {
            match code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.show_detail = false,
                KeyCode::Char('o') => self.open_selected(),
                KeyCode::Char('n') => self.open_release_popup(),
                KeyCode::Char('S') => self.open_series_view(),
                _ => {}
            }
            return;
        }

        match code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => self.quit = true,
            KeyCode::Tab => {
                self.tab = self.tab.next();
                self.selected = 0;
                self.offset = 0;
                self.rebuild_view();
            }
            KeyCode::Char('/') => {
                self.filtering = true;
                self.filter.clear();
                self.rebuild_view();
            }
            KeyCode::Char('s') => {
                self.sort_key = self.sort_key.next();
                self.rebuild_view();
            }
            KeyCode::Char('r') => {
                self.sort_desc = !self.sort_desc;
                self.rebuild_view();
            }
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::PageDown | KeyCode::Char('f') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.move_selection(20)
            }
            KeyCode::PageDown => self.move_selection(20),
            KeyCode::PageUp => self.move_selection(-20),
            KeyCode::Home | KeyCode::Char('g') => self.selected = 0,
            KeyCode::End | KeyCode::Char('G') => self.selected = self.len().saturating_sub(1),
            KeyCode::Enter if self.tab != Tab::Releases && !self.view.is_empty() => {
                self.show_detail = true;
            }
            KeyCode::Char('o') => self.open_selected(),
            KeyCode::Char('n') => self.open_release_popup(),
            KeyCode::Char('S') => self.open_series_view(),
            _ => {}
        }
    }

    /// Open the pending-releases popup for the selected book (no-op when the
    /// book's author/series has nothing pending).
    fn open_release_popup(&mut self) {
        if self.tab == Tab::Releases {
            return;
        }
        let matches = match self.selected_book() {
            Some(book) => self.releases_for_book(book),
            None => return,
        };
        if !matches.is_empty() {
            self.show_detail = false;
            self.release_sel = 0;
            self.release_popup = Some(matches);
        }
    }

    fn len(&self) -> usize {
        match self.tab {
            Tab::Releases => self.releases.len(),
            _ => self.view.len(),
        }
    }

    fn move_selection(&mut self, delta: i64) {
        let len = self.len();
        if len == 0 {
            self.selected = 0;
            return;
        }
        let new = self.selected as i64 + delta;
        self.selected = new.clamp(0, len as i64 - 1) as usize;
    }

    pub fn selected_book(&self) -> Option<&Book> {
        self.view.get(self.selected).map(|&i| &self.books[i])
    }

    /// Rebuild `view` for the current tab, filter, and sort.
    pub fn rebuild_view(&mut self) {
        let needle = self.filter.to_lowercase();
        let matches = |b: &Book| -> bool {
            if needle.is_empty() {
                return true;
            }
            b.title.to_lowercase().contains(&needle)
                || b.authors.iter().any(|a| a.to_lowercase().contains(&needle))
                || b.series_title
                    .as_deref()
                    .map(|s| s.to_lowercase().contains(&needle))
                    .unwrap_or(false)
        };

        let forgotten_asins: Vec<String> = if self.tab == Tab::Forgotten {
            score::forgotten(&self.books, 180)
                .iter()
                .map(|b| b.asin.clone())
                .collect()
        } else {
            Vec::new()
        };

        self.view = self
            .books
            .iter()
            .enumerate()
            .filter(|(_, b)| matches(b))
            .filter(|(_, b)| match self.tab {
                Tab::Forgotten => forgotten_asins.iter().any(|a| a == &b.asin),
                _ => true,
            })
            .map(|(i, _)| i)
            .collect();

        let key = self.sort_key;
        self.view.sort_by(|&ia, &ib| {
            let (a, b) = (&self.books[ia], &self.books[ib]);
            let ord = match key {
                SortKey::NewReleases => self.release_counts[ia].cmp(&self.release_counts[ib]),
                SortKey::PurchaseDate => a.purchase_date.cmp(&b.purchase_date),
                SortKey::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                SortKey::Author => a.authors.first().cmp(&b.authors.first()),
                SortKey::Series => (a.series_title.as_deref(), sequence_num(a))
                    .partial_cmp(&(b.series_title.as_deref(), sequence_num(b)))
                    .unwrap_or(std::cmp::Ordering::Equal),
                SortKey::Length => a.runtime_length_min.cmp(&b.runtime_length_min),
                SortKey::Percent => a
                    .percent_complete
                    .partial_cmp(&b.percent_complete)
                    .unwrap_or(std::cmp::Ordering::Equal),
                SortKey::Rating => a
                    .rating
                    .partial_cmp(&b.rating)
                    .unwrap_or(std::cmp::Ordering::Equal),
                SortKey::ReleaseDate => a.release_date.cmp(&b.release_date),
            };
            if self.sort_desc {
                ord.reverse()
            } else {
                ord
            }
        });

        let len = self.len();
        if self.selected >= len {
            self.selected = len.saturating_sub(1);
        }
    }

    pub fn verdict(&self, book: &Book) -> Verdict {
        score::verdict(book)
    }
}

/// Numeric prefix of a sequence like "1.5" or "Book 3", for sane series order.
fn sequence_num(book: &Book) -> f64 {
    seq_value(book.series_sequence.as_deref())
}

fn seq_value(seq: Option<&str>) -> f64 {
    seq.and_then(|s| {
        let cleaned: String = s
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        cleaned.parse().ok()
    })
    .unwrap_or(f64::MAX)
}
