use std::io::Write;
use std::path::Path;

use anyhow::{bail, Context};
use audibility_core::api::Client;
use audibility_core::auth::{oauth, register, AuthFile, Locale};
use audibility_core::{db, import, paths, sync};

fn open_db() -> anyhow::Result<rusqlite::Connection> {
    Ok(db::open(&paths::db_path())?)
}

fn load_auth() -> anyhow::Result<Option<AuthFile>> {
    let path = paths::auth_path();
    if path.exists() {
        Ok(Some(AuthFile::load(&path)?))
    } else {
        Ok(None)
    }
}

pub async fn login(country: String) -> anyhow::Result<()> {
    let locale = Locale::from_country_code(&country)?;
    let request = oauth::build_oauth_request(&locale);

    println!("Opening Amazon sign-in in your browser. Log in normally (2FA included).");
    println!("After login you will land on a \"Sorry, Page not found\" error page — that IS");
    println!("success. Its URL contains /ap/maplanding and your authorization code.");
    println!("Copy that full URL from the address bar and paste it below (this prompt must");
    println!("stay open — the code only works with this run's login attempt).\n");
    if webbrowser::open(&request.url).is_err() {
        println!(
            "Could not open a browser automatically; open this URL yourself:\n\n{}\n",
            request.url
        );
    }

    print!("Paste the maplanding URL: ");
    std::io::stdout().flush()?;
    let pasted = read_long_line()?;

    let code = oauth::extract_authorization_code(&pasted)?;
    println!("Registering virtual device with Amazon...");
    let registration = register::register_device(&locale, &request, &code).await?;

    let auth = AuthFile::from_registration(&registration, locale.country_code);
    auth.save(&paths::auth_path())?;
    println!(
        "Registered. Auth saved to {} (mkb79 format — audible-cli and Libation can reuse it).",
        paths::auth_path().display()
    );
    println!("This device appears in your Amazon device list as \"Audible for iPhone\".");
    println!("Run `audibility sync` to pull your library.");
    Ok(())
}

/// Read one line of arbitrary length from the terminal. The macOS tty
/// canonical-mode buffer rejects lines over 1024 bytes (it just beeps), and
/// the maplanding URL is well past that — so read in raw mode instead.
fn read_long_line() -> anyhow::Result<String> {
    use std::io::IsTerminal;

    if !std::io::stdin().is_terminal() {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        return Ok(line);
    }

    use crossterm::event::{read, Event, KeyCode, KeyEventKind, KeyModifiers};
    use crossterm::terminal;

    terminal::enable_raw_mode()?;
    let mut buf = String::new();
    let result = loop {
        match read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                KeyCode::Enter => break Ok(buf.clone()),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    break Err(anyhow::anyhow!("cancelled"));
                }
                KeyCode::Char(c) => {
                    buf.push(c);
                    print!("{c}");
                    std::io::stdout().flush()?;
                }
                KeyCode::Backspace => {
                    let removed = buf.pop().is_some();
                    if removed {
                        print!("\x08 \x08");
                        std::io::stdout().flush()?;
                    }
                }
                _ => {}
            },
            // Delivered instead of key events when bracketed paste is active.
            Event::Paste(text) => {
                buf.push_str(&text);
                print!("{text}");
                std::io::stdout().flush()?;
            }
            _ => {}
        }
    };
    terminal::disable_raw_mode()?;
    println!();
    result
}

pub async fn deregister() -> anyhow::Result<()> {
    let auth = load_auth()?.context("no auth file — nothing to deregister")?;
    let locale = Locale::from_country_code(&auth.locale_code)?;
    register::deregister_device(&locale, &auth.access_token).await?;
    std::fs::remove_file(paths::auth_path())?;
    println!("Device deregistered and auth file removed.");
    Ok(())
}

pub fn import(file: &Path) -> anyhow::Result<()> {
    let conn = open_db()?;
    let summary = import::import_file(&conn, file)?;
    println!(
        "Imported {} books ({} new or changed) into {}",
        summary.total,
        summary.changed,
        paths::db_path().display()
    );
    Ok(())
}

pub async fn sync(full: bool, quiet: bool) -> anyhow::Result<()> {
    let conn = open_db()?;
    let auth = load_auth()?;

    // Library sync needs auth; release polling is public and works without.
    if let Some(auth) = auth {
        let locale = Locale::from_country_code(&auth.locale_code)?;
        let client = Client::new(locale, Some(auth));
        let full = full || sync::full_sync_due(&conn)?;
        if full && !quiet {
            println!("Full library refresh (runs weekly to catch progress changes).");
        }
        let summary = sync::sync_library(&client, &conn, full).await?;
        if !quiet {
            println!(
                "Library: {} items fetched, {} new or changed.",
                summary.items_seen, summary.items_changed
            );
        }
        let releases = sync::check_releases(&client, &conn).await?;
        report_releases(&conn, releases, quiet)?;
    } else if db::books::count(&conn)? > 0 {
        // Imported library, no auth: release polling still works.
        let client = Client::anonymous(Locale::from_country_code("us")?);
        if !quiet {
            println!("No auth file — skipping library sync (release check still runs).");
            println!("Run `audibility login`, or re-import a fresh audible-cli export.");
        }
        let releases = sync::check_releases(&client, &conn).await?;
        report_releases(&conn, releases, quiet)?;
    } else {
        bail!("empty library and no auth — run `audibility login` or `audibility import` first");
    }
    Ok(())
}

fn report_releases(
    conn: &rusqlite::Connection,
    summary: sync::ReleaseSummary,
    quiet: bool,
) -> anyhow::Result<()> {
    if !quiet {
        println!(
            "Release check: {} authors/series polled, {} new release(s).",
            summary.sources_polled,
            summary.new_releases.len()
        );
    }
    for rel in &summary.new_releases {
        let line = format!(
            "{} — {}{}",
            rel.author.as_deref().unwrap_or("Unknown author"),
            rel.title.as_deref().unwrap_or(&rel.asin),
            rel.release_date
                .as_deref()
                .map(|d| format!(" ({})", crate::config::display_date(Some(d))))
                .unwrap_or_default()
        );
        if quiet {
            crate::notify::desktop("New audiobook release", &line);
        } else {
            println!("  NEW: {line}");
        }
        db::releases::mark_notified(conn, &rel.asin)?;
    }
    Ok(())
}

pub fn releases() -> anyhow::Result<()> {
    let conn = open_db()?;
    let active = db::releases::list_active(&conn)?;
    if active.is_empty() {
        println!("No pending releases. Run `audibility sync` to check.");
        return Ok(());
    }
    for rel in active {
        println!(
            "[{:.1}] {} — {} ({}) {}",
            rel.score,
            rel.author.as_deref().unwrap_or("?"),
            rel.title.as_deref().unwrap_or(&rel.asin),
            match crate::config::display_date(rel.release_date.as_deref()) {
                d if d.is_empty() => "release date unknown".to_string(),
                d => d,
            },
            rel.series_title
                .as_deref()
                .map(|s| format!("[{s} #{}]", rel.series_sequence.as_deref().unwrap_or("?")))
                .unwrap_or_default()
        );
    }
    Ok(())
}
