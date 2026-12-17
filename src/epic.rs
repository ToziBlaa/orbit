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
    scan_dir(&manifests_dir())
}

/// Lit les manifestes (.item) d'un dossier : un fichier JSON par jeu installé.
pub fn scan_dir(dir: &std::path::Path) -> Vec<EpicGame> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        // Certains fichiers commencent par une marque d'ordre des octets
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) else { continue };
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let categories: Vec<&str> = v.get("AppCategories").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(|c| c.as_str()).collect()).unwrap_or_default();
        let app_name = s("AppName");
        let title = s("DisplayName");
        let exe = s("LaunchExecutable");
        let main = s("MainGameAppName");
        // On ignore les extensions, les installations inachevées et ce qui ne se lance pas
        if app_name.is_empty()
            || title.is_empty()
            || exe.is_empty()
            || (!main.is_empty() && main != app_name)
            || categories.iter().any(|c| matches!(*c, "engines" | "plugins" | "addons"))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Manifeste au format réel de l'Epic Games Launcher (champs utiles + quelques autres).
    fn item(name: &str, app: &str, main: &str, exe: &str, incomplete: bool, categories: &str) -> String {
        format!(
            r#"{{
	"FormatVersion": 0,
	"bIsIncompleteInstall": {incomplete},
	"LaunchCommand": "",
	"LaunchExecutable": "{exe}",
	"ManifestLocation": "C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests",
	"bIsApplication": true,
	"bIsExecutable": true,
	"AppCategories": {categories},
	"DisplayName": "{name}",
	"InstallLocation": "D:/Epic/{name}",
	"CatalogNamespace": "ns{app}",
	"CatalogItemId": "item{app}",
	"AppName": "{app}",
	"MainGameAppName": "{main}"
}}"#
        )
    }

    #[test]
    fn lit_les_jeux_epic_et_ignore_le_reste() {
        let dir = std::env::temp_dir().join(format!("orbit-epic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = |f: &str, t: String| std::fs::write(dir.join(f), t).unwrap();
        let games = r#"["public","games","applications"]"#;
        w("A.item", item("Hades", "Min", "Min", "Hades.exe", false, games));
        // Un jeu dont le fichier commence par une marque d'ordre des octets
        w("B.item", format!("{}{}", '\u{feff}', item("Celeste", "Salt", "", "Celeste.exe", false, games)));
        // Une extension (DLC) du premier jeu, une installation inachevée, un moteur
        w("C.item", item("Hades Soundtrack", "MinDlc", "Min", "x.exe", false, games));
        w("D.item", item("Half Installed", "Half", "Half", "Half.exe", true, games));
        w("E.item", item("Unreal Engine", "UE", "UE", "UE.exe", false, r#"["engines","applications"]"#));
        w("F.item", "pas du json".into());
        w("G.txt", item("Pas un manifeste", "No", "No", "No.exe", false, games));

        let found = scan_dir(&dir);
        let titles: Vec<&str> = found.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["Celeste", "Hades"]);
        let hades = found.iter().find(|g| g.title == "Hades").unwrap();
        assert_eq!(hades.uri, "com.epicgames.launcher://apps/nsMin%3AitemMin%3AMin?action=launch&silent=true");
        assert_eq!(hades.install_dir, "D:/Epic/Hades");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dossier_absent_donne_une_liste_vide() {
        assert!(scan_dir(std::path::Path::new("/ce/dossier/n/existe/pas")).is_empty());
    }
}
