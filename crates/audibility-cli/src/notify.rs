//! macOS desktop notifications via osascript — the only approach that works
//! reliably from a bare (non-bundled) binary. The Rust notification crates
//! ride the deprecated NSUserNotification API and need an app bundle id.

/// Best-effort; failures are logged and swallowed (a missed toast should
/// never fail a sync run).
pub fn desktop(title: &str, message: &str) {
    #[cfg(target_os = "macos")]
    {
        // argv-passing sidesteps quote escaping/injection in the script body
        let script = r#"on run argv
    display notification (item 2 of argv) with title (item 1 of argv)
end run"#;
        let result = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .arg(title)
            .arg(message)
            .output();
        if let Err(e) = result {
            tracing::warn!("osascript notification failed: {e}");
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        tracing::info!("notification: {title}: {message}");
    }
}
