//! Emplacements des données du launcher.

use std::path::PathBuf;

/// Dossier des données : à côté du programme (`data`), ou `ORBIT_DATA` s'il est défini.
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("ORBIT_DATA") {
        return PathBuf::from(p);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().unwrap_or(std::path::Path::new(".")).join("data")
}

pub fn library_file() -> PathBuf {
    data_dir().join("library.json")
}

pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn art_dir() -> PathBuf {
    data_dir().join("art")
}

/// Identifiant d'un jeu utilisable comme nom de dossier.
pub fn safe_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
