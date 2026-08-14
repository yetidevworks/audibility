mod app;
mod draw;

use audibility_core::auth::{AuthFile, Locale};
use audibility_core::{db, paths};

use crate::config;

pub fn run() -> anyhow::Result<()> {
    let conn = db::open(&paths::db_path())?;
    let books = db::books::list_all(&conn)?;
    let releases = db::releases::list_active(&conn)?;

    if books.is_empty() {
        println!("Library is empty. Get your books in with either:");
        println!("  audibility login && audibility sync   (native sync)");
        println!("  audibility import library.json        (from: audible library export -f json)");
        return Ok(());
    }

    // Marketplace for links and catalog lookups, from the auth file when present.
    let locale = AuthFile::load(&paths::auth_path())
        .ok()
        .and_then(|a| Locale::from_country_code(&a.locale_code).ok())
        .unwrap_or_else(|| Locale::from_country_code("us").expect("us locale exists"));

    let cfg = config::load();
    let mut app = app::App::new(books, releases, locale, cfg);
    let terminal = ratatui::init();
    let _ = crossterm::execute!(
        std::io::stdout(),
        crossterm::event::EnableMouseCapture
    );
    let result = app.run(terminal);
    let _ = crossterm::execute!(
        std::io::stdout(),
        crossterm::event::DisableMouseCapture
    );
    ratatui::restore();
    result
}
