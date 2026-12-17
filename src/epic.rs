//! Lecture des jeux installés par Epic Games (fichiers locaux, en lecture seule).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

/// Dossier de données de l'Epic Games Launcher récent (il y tient le journal des installations).
fn app_data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let from_registry = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("SOFTWARE\\Epic Games\\EpicGamesLauncher")
            .and_then(|k| k.get_value::<String, _>("AppDataPath"))
            .ok()
            .map(PathBuf::from);
        let default = std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("com.epicgames.eglv2"));
        from_registry.filter(|p| p.is_dir()).or(default)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Vrai si l'Epic Games Launcher est présent sur cette machine.
pub fn installed() -> bool {
    epic_root().map_or(false, |p| p.is_dir()) || app_data_dir().map_or(false, |p| p.join("installations.jsonl").is_file())
}

fn manifests_dir() -> PathBuf {
    epic_root().unwrap_or_default().join("Data").join("Manifests")
}

pub fn scan() -> Vec<EpicGame> {
    let mut out = scan_dir(&manifests_dir());
    if let Some(dir) = app_data_dir() {
        for g in scan_eosh(&dir) {
            if !out.iter().any(|o| o.app_name == g.app_name) {
                out.push(g);
            }
        }
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

/// Le Epic Games Launcher récent ne dépose plus de manifestes : il tient un journal
/// (`installations.jsonl`, une ligne par événement, la dernière ligne d'une installation fait foi)
/// et garde les titres dans `cache/prod/catalog-cache.json`.
pub fn scan_eosh(app_data: &Path) -> Vec<EpicGame> {
    let Ok(text) = std::fs::read_to_string(app_data.join("installations.jsonl")) else { return Vec::new() };
    let mut latest: HashMap<String, serde_json::Value> = HashMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim_start_matches('\u{feff}')) else { continue };
        let Some(id) = v.get("installationId").and_then(|x| x.as_str()) else { continue };
        if v.get("deleted").and_then(|x| x.as_bool()).unwrap_or(false) {
            latest.remove(id);
        } else {
            latest.insert(id.to_string(), v);
        }
    }
    let catalog: serde_json::Value = std::fs::read_to_string(app_data.join("cache").join("prod").join("catalog-cache.json"))
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or(serde_json::Value::Null);

    let mut out: Vec<EpicGame> = Vec::new();
    for v in latest.values() {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let (dir, exe, namespace, item_id, artifact) = (s("dir"), s("launchExecutable"), s("namespace"), s("itemId"), s("artifactId"));
        // Une installation inachevée, sans programme à lancer (ex. morceau d'un autre jeu) ne se joue pas
        if !v.get("complete").and_then(|x| x.as_bool()).unwrap_or(false) || dir.is_empty() || exe.is_empty() || artifact.is_empty() {
            continue;
        }
        let item = catalog.get("items").and_then(|i| i.get(&item_id)).and_then(|i| i.get("item"));
        // Les extensions (DLC) pointent vers le jeu principal
        if let Some(main) = item.and_then(|i| i.get("mainGameItem")).and_then(|m| m.get("id")).and_then(|x| x.as_str()) {
            if main != item_id {
                continue;
            }
        }
        let title = item
            .and_then(|i| i.get("title"))
            .and_then(|t| t.as_str())
            .map(str::to_string)
            .or_else(|| dir.replace('\\', "/").rsplit('/').next().map(str::to_string))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let uri = format!("com.epicgames.launcher://apps/{namespace}%3A{item_id}%3A{artifact}?action=launch&silent=true");
        out.push(EpicGame { app_name: artifact, title, install_dir: dir, uri });
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

/// Lit les manifestes (.item) d'un dossier : un fichier JSON par jeu installé.
pub fn scan_dir(dir: &Path) -> Vec<EpicGame> {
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

    /// Journal et catalogue copiés du format réel du Epic Games Launcher récent (Among Us installé).
    #[test]
    fn lit_le_journal_du_launcher_recent() {
        let dir = std::env::temp_dir().join(format!("orbit-eosh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cache").join("prod")).unwrap();
        let journal = [
            r#"{"version":1,"writtenAt":"2026-12-15T23:16:52Z","entries":8}"#,
            // Among Us : d'abord inachevé, puis complet
            r#"{"installationId":"AMONG","complete":false,"dir":"C:\\Users\\x\\Epic Games\\AmongUs","platform":"Windows","namespace":"ns1","itemId":"item1","artifactId":"art1","launchCommand":"","launchExecutable":"Among Us.exe"}"#,
            r#"{"installationId":"AMONG","complete":true,"dir":"C:\\Users\\x\\Epic Games\\AmongUs","platform":"Windows","namespace":"ns1","itemId":"item1","artifactId":"art1","version":"7793","launchCommand":"","launchExecutable":"Among Us.exe"}"#,
            // Un jeu désinstallé
            r#"{"installationId":"GONE","complete":true,"dir":"C:\\Program Files\\Epic Games\\Hogwarts","namespace":"ns2","itemId":"item2","artifactId":"art2","launchExecutable":"Hogwarts.exe"}"#,
            r#"{"installationId":"GONE","deleted":true}"#,
            // Un morceau sans programme à lancer, et un DLC
            r#"{"installationId":"CHUNK","complete":true,"dir":"C:\\Program Files\\Epic Games\\Fortnite","namespace":"fn","itemId":"item3","artifactId":"art3","launchExecutable":""}"#,
            r#"{"installationId":"DLC","complete":true,"dir":"D:\\Games\\Truck","namespace":"ns4","itemId":"item4","artifactId":"art4","launchExecutable":"x.exe"}"#,
            // Un jeu que le catalogue ne connaît pas : le titre vient du dossier
            r#"{"installationId":"INCONNU","complete":true,"dir":"D:\\Games\\Mon Jeu","namespace":"ns5","itemId":"item5","artifactId":"art5","launchExecutable":"jeu.exe"}"#,
        ]
        .join("\n");
        std::fs::write(dir.join("installations.jsonl"), journal).unwrap();
        std::fs::write(
            dir.join("cache").join("prod").join("catalog-cache.json"),
            r#"{"schemaVersion":1,"items":{
                "item1":{"item":{"id":"item1","title":"Among Us","mainGameItem":null}},
                "item4":{"item":{"id":"item4","title":"Truck DLC","mainGameItem":{"id":"item9"}}}
            }}"#,
        )
        .unwrap();

        let found = scan_eosh(&dir);
        let titles: Vec<&str> = found.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["Among Us", "Mon Jeu"]);
        assert_eq!(found[0].app_name, "art1");
        assert_eq!(found[0].uri, "com.epicgames.launcher://apps/ns1%3Aitem1%3Aart1?action=launch&silent=true");
        assert_eq!(found[0].install_dir, "C:\\Users\\x\\Epic Games\\AmongUs");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dossier_absent_donne_une_liste_vide() {
        assert!(scan_dir(std::path::Path::new("/ce/dossier/n/existe/pas")).is_empty());
    }
}
