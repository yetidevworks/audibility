//! launchd agent management: daily `audibility sync --quiet` in the
//! background, so new releases arrive even when the TUI never opens.

use std::path::PathBuf;
use std::process::Command;

use anyhow::Context;

const LABEL: &str = "com.yetidevworks.audibility.sync";

fn plist_path() -> anyhow::Result<PathBuf> {
    let home = std::env::var("HOME").context("HOME not set")?;
    Ok(PathBuf::from(home).join(format!("Library/LaunchAgents/{LABEL}.plist")))
}

fn log_dir() -> anyhow::Result<PathBuf> {
    let home = std::env::var("HOME").context("HOME not set")?;
    Ok(PathBuf::from(home).join("Library/Logs"))
}

pub fn install(hour: u8) -> anyhow::Result<()> {
    let binary = std::env::current_exe().context("cannot resolve own binary path")?;
    let logs = log_dir()?;
    // StartCalendarInterval (not StartInterval): launchd runs a missed
    // calendar job on wake, which is what a laptop needs for "daily".
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{binary}</string>
        <string>sync</string>
        <string>--quiet</string>
    </array>
    <key>StartCalendarInterval</key>
    <dict>
        <key>Hour</key>
        <integer>{hour}</integer>
        <key>Minute</key>
        <integer>15</integer>
    </dict>
    <key>RunAtLoad</key>
    <false/>
    <key>StandardOutPath</key>
    <string>{logs}/audibility-sync.log</string>
    <key>StandardErrorPath</key>
    <string>{logs}/audibility-sync.err</string>
</dict>
</plist>
"#,
        binary = binary.display(),
        logs = logs.display(),
    );

    let path = plist_path()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, plist)?;

    let uid = unsafe { libc_getuid() };
    // Re-bootstrap cleanly if already installed.
    let _ = Command::new("launchctl")
        .args(["bootout", &format!("gui/{uid}/{LABEL}")])
        .output();
    let status = Command::new("launchctl")
        .args(["bootstrap", &format!("gui/{uid}")])
        .arg(&path)
        .status()?;
    if !status.success() {
        anyhow::bail!(
            "launchctl bootstrap failed (plist written to {})",
            path.display()
        );
    }
    println!(
        "Agent installed: daily sync at {hour:02}:15, logs in {}/audibility-sync.log",
        log_dir()?.display()
    );
    Ok(())
}

pub fn uninstall() -> anyhow::Result<()> {
    let uid = unsafe { libc_getuid() };
    let _ = Command::new("launchctl")
        .args(["bootout", &format!("gui/{uid}/{LABEL}")])
        .output();
    let path = plist_path()?;
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    println!("Agent removed.");
    Ok(())
}

unsafe fn libc_getuid() -> u32 {
    // std has no direct getuid; this avoids pulling in the libc crate.
    extern "C" {
        fn getuid() -> u32;
    }
    getuid()
}
