//! Windows/platform helpers: where the app's data lives.
//!
//! Step 1 stores only the editor-test document. It goes in the user's
//! local app-data folder, never beside the executable (docs/04), so the
//! test survives closing/reopening and moving the binary.

use std::path::PathBuf;

/// Folder holding app data: `%LOCALAPPDATA%\tratebly`.
pub fn data_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("tratebly")
    } else {
        PathBuf::from("tratebly-data")
    }
}

/// The editor-test document file.
pub fn editor_test_file() -> PathBuf {
    data_dir().join("editor-test.md")
}

/// Today's local calendar date as `YYYY-MM-DD` (docs/05 `day` columns
/// are local dates; an app-closed streak recalculation starts from
/// local midnight, docs/03).
pub fn today_local() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The SQLite database file (step 2). One file in local app data,
/// never beside the executable (docs/04).
pub fn database_file() -> PathBuf {
    data_dir().join("tratebly.db")
}

/// Load the saved editor-test document, or an empty string if there is
/// none yet. The app starts empty (docs/01); nothing is seeded.
pub fn load_editor_test() -> String {
    std::fs::read_to_string(editor_test_file()).unwrap_or_default()
}

/// Save the editor-test document. Returns the path written.
pub fn save_editor_test(text: &str) -> std::io::Result<PathBuf> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let path = editor_test_file();
    std::fs::write(&path, text)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_then_load_is_byte_identical_for_mixed_text() {
        // Note: this writes the real editor-test file. The test then
        // restores whatever was there before, so running the test
        // suite never destroys a user's saved test document.
        let path = editor_test_file();
        let previous = std::fs::read_to_string(&path).ok();
        let text = "Hello مرحبا\n\n- **مهم**\n- mixed بالعالم 123";
        save_editor_test(text).unwrap();
        assert_eq!(load_editor_test(), text);
        match previous {
            Some(old) => {
                std::fs::write(&path, old).unwrap();
            }
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}
