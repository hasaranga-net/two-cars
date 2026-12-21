//! Cross-platform high-score and settings persistence.
//!
//! On Android, attempts the app's private data directory first (falling back
//! gracefully to in-memory only if filesystem access is unavailable). On desktop,
//! stores a tiny plain-text file in the current directory or OS config folder.

use std::fs;
use std::path::PathBuf;

const FILE_NAME: &str = "two_cars_save.txt";

#[derive(Clone, Copy, Debug, Default)]
pub struct SaveData {
    pub best_score: u32,
    pub muted: bool,
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    #[cfg(target_os = "android")]
    {
        paths.push(PathBuf::from(format!(
            "/data/data/com.twocars.game/files/{FILE_NAME}"
        )));
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(dir) = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        {
            paths.push(PathBuf::from(dir).join("two_cars").join(FILE_NAME));
        }
        if let Some(home) = std::env::var_os("HOME") {
            paths.push(
                PathBuf::from(home)
                    .join(".config")
                    .join("two_cars")
                    .join(FILE_NAME),
            );
        }
        paths.push(PathBuf::from(FILE_NAME));
    }
    paths
}

pub fn load_save() -> SaveData {
    for path in candidate_paths() {
        if let Ok(content) = fs::read_to_string(&path) {
            return parse_save(&content);
        }
    }
    SaveData::default()
}

pub fn persist_save(data: SaveData) {
    let content = format!("best={}\nmuted={}\n", data.best_score, data.muted);
    for path in candidate_paths() {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if fs::write(&path, &content).is_ok() {
            return;
        }
    }
}

fn parse_save(content: &str) -> SaveData {
    let mut data = SaveData::default();
    for line in content.lines() {
        let mut parts = line.splitn(2, '=');
        let key = parts.next().unwrap_or("").trim();
        let val = parts.next().unwrap_or("").trim();
        match key {
            "best" => {
                if let Ok(v) = val.parse::<u32>() {
                    data.best_score = v;
                }
            }
            "muted" => {
                if let Ok(v) = val.parse::<bool>() {
                    data.muted = v;
                }
            }
            _ => {}
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_save_roundtrip() {
        let s = "best=42\nmuted=true\n";
        let d = parse_save(s);
        assert_eq!(d.best_score, 42);
        assert!(d.muted);
    }
}
