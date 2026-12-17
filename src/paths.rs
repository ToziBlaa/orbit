//! Emplacements des données du launcher.

use std::path::PathBuf;

/// Dossier des données : `ORBIT_DATA` s'il est défini ; sous Windows, `data` à côté du programme
/// (Orbit reste portable) ; ailleurs, le dossier de données de l'utilisateur, car le programme
/// est souvent dans un emplacement en lecture seule (AppImage, paquet, application macOS).
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("ORBIT_DATA") {
        return PathBuf::from(p);
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            return if cfg!(target_os = "macos") {
                home.join("Library/Application Support/Orbit")
            } else {
                std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("orbit")
            };
        }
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
