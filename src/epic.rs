//! Lecture des jeux installés par Epic Games (fichiers locaux, en lecture seule).

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct EpicGame {
    pub app_name: String,
    pub title: String,
    pub install_dir: String,
    pub uri: String,
}

/// Dossier de l'Epic Games Launcher (Windows et macOS ; il n'existe pas sous Linux).
fn epic_root() -> Option<PathBuf> {
    if cfg!(windows) {
        let base = std::env::var("PROGRAMDATA").unwrap_or_else(|_| "C:\\ProgramData".into());
        Some(PathBuf::from(base).join("Epic").join("EpicGamesLauncher"))
    } else if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        Some(home.join("Library/Application Support/Epic/EpicGamesLauncher"))
    } else {
        None
    }
}

/// Vrai si l'Epic Games Launcher est présent sur cette machine.
pub fn installed() -> bool {
    epic_root().map_or(false, |p| p.is_dir())
}

fn manifests_dir() -> PathBuf {
    epic_root().unwrap_or_default().join("Data").join("Manifests")
}

pub fn scan() -> Vec<EpicGame> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(manifests_dir()) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let app_name = s("AppName");
        let title = s("DisplayName");
        let exe = s("LaunchExecutable");
        let main = s("MainGameAppName");
        // On ignore les extensions, les installations inachevées et ce qui ne se lance pas
        if app_name.is_empty()
            || title.is_empty()
            || exe.is_empty()
            || (!main.is_empty() && main != app_name)
            || v.get("bIsIncompleteInstall").and_then(|x| x.as_bool()).unwrap_or(false)
        {
            continue;
        }
        let uri = format!(
            "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
            s("CatalogNamespace"),
            s("CatalogItemId"),
            app_name
        );
        out.push(EpicGame { app_name, title, install_dir: s("InstallLocation"), uri });
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}
