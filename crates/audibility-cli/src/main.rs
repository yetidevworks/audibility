mod agent;
mod commands;
mod config;
mod notify;
mod tui;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "audibility", version, about = "Your Audible library, sorted — and a heads-up when the series you love get new books")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Register this machine as a virtual Audible device (opens a browser)
    Login {
        /// Marketplace country code: us, uk, ca, au, de, fr, it, es, jp, in, br
        #[arg(long, default_value = "us")]
        country: String,
    },
    /// Remove the virtual device from your Amazon account
    Deregister,
    /// Import an audible-cli export (audible library export -f json)
    Import {
        /// Path to library.json
        file: std::path::PathBuf,
    },
    /// Sync the library and check for new releases
    Sync {
        /// Refetch the entire library now (progress changes on owned books
        /// need this; also happens automatically when the last full pass is
        /// over a week old)
        #[arg(long)]
        full: bool,
        /// No output except errors; desktop-notify on new releases
        #[arg(long)]
        quiet: bool,
    },
    /// Show pending new releases in the terminal
    Releases,
    /// Install the launchd agent for daily background sync
    InstallAgent {
        /// Hour of day to run (0-23)
        #[arg(long, default_value_t = 9)]
        hour: u8,
    },
    /// Remove the launchd agent
    UninstallAgent,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    match cli.command {
        None => tui::run(),
        Some(Command::Login { country }) => block_on(commands::login(country)),
        Some(Command::Deregister) => block_on(commands::deregister()),
        Some(Command::Import { file }) => commands::import(&file),
        Some(Command::Sync { full, quiet }) => block_on(commands::sync(full, quiet)),
        Some(Command::Releases) => commands::releases(),
        Some(Command::InstallAgent { hour }) => agent::install(hour),
        Some(Command::UninstallAgent) => agent::uninstall(),
    }
}

/// The TUI is fully synchronous; only network commands need a runtime.
fn block_on<F: std::future::Future<Output = anyhow::Result<()>>>(fut: F) -> anyhow::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(fut)
}
