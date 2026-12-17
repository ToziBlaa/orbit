//! Lecture de la bibliothèque Steam installée (fichiers locaux, en lecture seule).

use crate::vdf;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SteamGame {
    pub appid: u64,
    pub name: String,
    pub install_dir: String,
    /// Temps de jeu en minutes (celui que Steam affiche)
    pub playtime_min: u64,
    pub last_played: u64,
}

/// Dossier d'installation de Steam.
pub fn steam_root() -> Option<PathBuf> {
    steam_candidates().into_iter().find(|p| p.join("steamapps").is_dir())
}

#[cfg(windows)]
fn steam_candidates() -> Vec<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let mut out = Vec::new();
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
        if let Ok(p) = key.get_value::<String, _>("SteamPath") {
            out.push(PathBuf::from(p.replace('/', "\\")));
        }
    }
    out.push(PathBuf::from("C:\\Program Files (x86)\\Steam"));
    out
}

/// Emplacements possibles de Steam sous Linux et macOS, à partir du dossier personnel.
#[allow(dead_code)] // inutilisée sous Windows, mais testée partout
fn home_candidates(home: &Path, mac: bool) -> Vec<PathBuf> {
    if mac {
        return vec![home.join("Library/Application Support/Steam")];
    }
    vec![
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
        home.join(".steam/root"),
        // Steam installé en Flatpak ou en Snap
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
    ]
}

#[cfg(not(windows))]
fn steam_candidates() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home_candidates(&home, cfg!(target_os = "macos"))
}

fn library_folders(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf()];
    if let Ok(text) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        let v = vdf::parse(&text);
        if let Some(lf) = v.get("libraryfolders") {
            for (_, entry) in lf.entries() {
                // Nouveau format : une table avec "path". Ancien format : le chemin directement.
                let path = entry.get("path").and_then(|p| p.str()).or_else(|| entry.str());
                if let Some(p) = path {
                    let p = PathBuf::from(p);
                    if !out.iter().any(|o| o == &p) && p.join("steamapps").is_dir() {
                        out.push(p);
                    }
                }
            }
        }
    }
    out
}

/// Ce que Steam installe mais qui n'est pas un jeu.
fn is_tool(appid: u64, name: &str) -> bool {
    appid == 228980
        || name.starts_with("Proton")
        || name.starts_with("Steam Linux Runtime")
        || name.starts_with("Steamworks")
        || name.starts_with("Steam Controller")
}

fn local_stats(root: &Path) -> Vec<(u64, u64, u64)> {
    // (appid, minutes, dernière partie) de chaque compte Steam connu sur ce PC
    let mut out = Vec::new();
    let Ok(users) = std::fs::read_dir(root.join("userdata")) else { return out };
    for u in users.flatten() {
        let f = u.path().join("config").join("localconfig.vdf");
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let v = vdf::parse(&text);
        let Some(apps) = v.path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]) else { continue };
        for (id, a) in apps.entries() {
            let Ok(id) = id.parse::<u64>() else { continue };
            let minutes = a.get("Playtime").and_then(|v| v.str()).and_then(|s| s.parse().ok()).unwrap_or(0);
            let last = a.get("LastPlayed").and_then(|v| v.str()).and_then(|s| s.parse().ok()).unwrap_or(0);
            out.push((id, minutes, last));
        }
    }
    out
}

/// Tous les jeux Steam installés.
pub fn scan() -> Vec<SteamGame> {
    match steam_root() {
        Some(root) => scan_root(&root),
        None => Vec::new(),
    }
}

/// Les jeux installés d'une installation de Steam donnée (ses bibliothèques, son temps de jeu).
pub fn scan_root(root: &Path) -> Vec<SteamGame> {
    let root = root.to_path_buf();
    let stats = local_stats(&root);
    let mut games = Vec::new();
    for lib in library_folders(&root) {
        let steamapps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&steamapps) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
            let v = vdf::parse(&text);
            let Some(st) = v.get("AppState") else { continue };
            let get = |k: &str| st.get(k).and_then(|v| v.str()).unwrap_or("").to_string();
            let appid: u64 = get("appid").parse().unwrap_or(0);
            let flags: u64 = get("StateFlags").parse().unwrap_or(0);
            let title = get("name");
            // 4 = entièrement installé
            if appid == 0 || flags & 4 == 0 || title.is_empty() || is_tool(appid, &title) {
                continue;
            }
            let (minutes, mut last) = stats
                .iter()
                .filter(|s| s.0 == appid)
                .fold((0, 0), |a, s| (a.0.max(s.1), a.1.max(s.2)));
            last = last.max(get("LastPlayed").parse().unwrap_or(0));
            let dir = steamapps.join("common").join(get("installdir"));
            games.push(SteamGame {
                appid,
                name: title,
                install_dir: dir.to_string_lossy().to_string(),
                playtime_min: minutes,
                last_played: last,
            });
        }
    }
    games.sort_by_key(|g| g.appid);
    games.dedup_by_key(|g| g.appid);
    games
}

/// Images déjà téléchargées par Steam pour ce jeu : (jaquette, bannière, logo).
pub fn cached_art(appid: u64) -> (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>) {
    let Some(root) = steam_root() else { return (None, None, None) };
    let dir = root.join("appcache").join("librarycache").join(appid.to_string());
    let find = |names: &[&str]| -> Option<PathBuf> {
        let mut stack = vec![dir.clone()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                    if names.iter().any(|w| n.eq_ignore_ascii_case(w)) {
                        return Some(p);
                    }
                }
            }
        }
        None
    };
    (
        find(&["library_600x900.jpg", "library_600x900_2x.jpg"]),
        find(&["library_hero.jpg"]),
        find(&["logo.png"]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn manifest(appid: u64, name: &str, flags: u64) -> String {
        format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{appid}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n}}\n")
    }

    /// Fausse installation de Steam : deux bibliothèques, un compte avec du temps de jeu.
    fn fake_steam(base: &Path, steam_dir: &str) -> PathBuf {
        let root = base.join(steam_dir);
        let second = base.join("disque-jeux").join("SteamLibrary");
        let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
        write(
            &root.join("steamapps/libraryfolders.vdf"),
            &format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                slash(&root),
                slash(&second)
            ),
        );
        write(&root.join("steamapps/appmanifest_1000.acf"), &manifest(1000, "Hollow Knight", 4));
        write(&root.join("steamapps/appmanifest_2348590.acf"), &manifest(2348590, "Proton 8.0", 4));
        write(&root.join("steamapps/appmanifest_3000.acf"), &manifest(3000, "Pas fini", 2));
        write(&second.join("steamapps/appmanifest_2000.acf"), &manifest(2000, "Celeste", 4));
        write(
            &root.join("userdata/1234/config/localconfig.vdf"),
            "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"1000\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1700000000\"\n\t\t\t\t\t\t\"Playtime\"\t\t\"125\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n",
        );
        root
    }

    #[test]
    fn trouve_steam_et_ses_jeux_selon_le_systeme() {
        let base = std::env::temp_dir().join(format!("orbit-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // (dossier personnel simulé, macOS ?, emplacement de Steam dans ce dossier)
        let cases = [
            ("linux-classique", false, ".local/share/Steam"),
            ("linux-lien", false, ".steam/steam"),
            ("linux-flatpak", false, ".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            ("linux-snap", false, "snap/steam/common/.local/share/Steam"),
            ("macos", true, "Library/Application Support/Steam"),
        ];
        for (name, mac, steam_dir) in cases {
            let home = base.join(name);
            let expected = fake_steam(&home, steam_dir);
            let found = home_candidates(&home, mac).into_iter().find(|p| p.join("steamapps").is_dir());
            assert_eq!(found.as_deref(), Some(expected.as_path()), "Steam introuvable pour {name}");

            let games = scan_root(&expected);
            let mut names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
            names.sort();
            assert_eq!(names, ["Celeste", "Hollow Knight"], "jeux de {name}");
            let hk = games.iter().find(|g| g.appid == 1000).unwrap();
            assert_eq!((hk.playtime_min, hk.last_played), (125, 1_700_000_000), "temps de jeu de {name}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
