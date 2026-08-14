use std::path::PathBuf;

use directories::ProjectDirs;

fn project_dirs() -> ProjectDirs {
    ProjectDirs::from("com", "yetidevworks", "audibility")
        .expect("could not determine a home directory")
}

/// `~/Library/Application Support/com.yetidevworks.audibility` on macOS,
/// overridable with `AUDIBILITY_DATA_DIR` (tests, side-by-side profiles).
pub fn data_dir() -> PathBuf {
    let dir = std::env::var_os("AUDIBILITY_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| project_dirs().data_dir().to_path_buf());
    std::fs::create_dir_all(&dir).ok();
    dir
}

pub fn db_path() -> PathBuf {
    data_dir().join("library.db")
}

/// Auth file in mkb79 (audible-cli / Libation) interchange format.
pub fn auth_path() -> PathBuf {
    data_dir().join("auth.json")
}
