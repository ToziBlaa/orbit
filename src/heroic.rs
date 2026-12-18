//! Heroic Games Launcher : jeux Epic, GOG et Amazon installés par Heroic, et jeux ajoutés à la main.
//!
//! Heroic existe sous Linux, Windows et macOS. Il range ses données en JSON dans son dossier de
//! configuration ; Orbit les lit sans rien modifier, puis lance chaque jeu par le lien
//! `heroic://launch/<boutique>/<jeu>` pour que Heroic applique ses propres réglages (Wine, options…).
//! Formats relevés dans le code source de Heroic (version 2.22) :
//! - Epic (legendary) : `legendaryConfig/legendary/installed.json`, objet `{ "<AppName>": { title, install_path, is_dlc… } }`
//! - GOG : `gog_store/installed.json` (`{ "installed": [ { appName, install_path … } ] }`),
//!   titres dans `store_cache/gog_library.json` (`{ "games": [ { app_name, title … } ] }`)
//! - Amazon (nile) : `nile_config/nile/installed.json` (`[ { id, path … } ]`) et `library.json` (`[ { product: { id, title } } ]`)
//! - jeux ajoutés à la main : `sideload_apps/library.json` (`{ "games": [ { app_name, title, install: { executable }, is_installed } ] }`)

use crate::model::Launch;
use crate::stores::StoreGame;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

/// Nom du dernier dossier d'un chemin (séparateurs Windows ou Unix).
fn last_name(path: &str) -> String {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

fn game(runner: &str, app_name: &str, title: String, install_dir: &str) -> StoreGame {
    StoreGame {
        id: format!("heroic:{runner}:{app_name}"),
        title,
        source: "heroic",
        install_dir: install_dir.to_string(),
        launch: Launch::Uri { uri: format!("heroic://launch/{runner}/{app_name}") },
    }
}

/// Jeux Epic installés par Heroic (legendary), sans les extensions (DLC).
pub fn epic_games(installed: &Value) -> Vec<StoreGame> {
    let Some(map) = installed.as_object() else { return Vec::new() };
    map.iter()
        .filter(|(_, g)| !g.get("is_dlc").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(|(key, g)| {
            let app = if text(g, "app_name").is_empty() { key.as_str() } else { text(g, "app_name") };
            let dir = text(g, "install_path");
            let title = if text(g, "title").is_empty() { last_name(dir) } else { text(g, "title").to_string() };
            (!title.is_empty()).then(|| game("legendary", app, title, dir))
        })
        .collect()
}

/// Jeux GOG installés par Heroic ; `library` donne les titres (sinon le nom du dossier).
pub fn gog_games(installed: &Value, library: Option<&Value>) -> Vec<StoreGame> {
    let Some(list) = installed.get("installed").and_then(|l| l.as_array()) else { return Vec::new() };
    let title_of = |app: &str| -> Option<String> {
        library?
            .get("games")?
            .as_array()?
            .iter()
            .find(|g| text(g, "app_name") == app)
            .map(|g| text(g, "title").to_string())
            .filter(|t| !t.is_empty())
    };
    list.iter()
        .filter(|g| !g.get("is_dlc").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(|g| {
            let app = text(g, "appName");
            let dir = text(g, "install_path");
            let title = title_of(app).unwrap_or_else(|| last_name(dir));
            (!app.is_empty() && !title.is_empty()).then(|| game("gog", app, title, dir))
        })
        .collect()
}

/// Jeux Amazon installés par Heroic (nile).
pub fn amazon_games(installed: &Value, library: Option<&Value>) -> Vec<StoreGame> {
    let Some(list) = installed.as_array() else { return Vec::new() };
    let title_of = |id: &str| -> Option<String> {
        library?
            .as_array()?
            .iter()
            .find_map(|g| g.get("product").filter(|p| text(p, "id") == id).map(|p| text(p, "title").to_string()))
            .filter(|t| !t.is_empty())
    };
    list.iter()
        .filter_map(|g| {
            let id = text(g, "id");
            let dir = text(g, "path");
            let title = title_of(id).unwrap_or_else(|| last_name(dir));
            (!id.is_empty() && !title.is_empty()).then(|| game("nile", id, title, dir))
        })
        .collect()
}

/// Jeux ajoutés à la main dans Heroic, seulement ceux qui sont marqués installés.
pub fn sideload_games(library: &Value) -> Vec<StoreGame> {
    let Some(list) = library.get("games").and_then(|l| l.as_array()) else { return Vec::new() };
    list.iter()
        .filter(|g| g.get("is_installed").and_then(|b| b.as_bool()).unwrap_or(true))
        .filter_map(|g| {
            let app = text(g, "app_name");
            let title = text(g, "title");
            let exe = g.get("install").map(|i| text(i, "executable")).unwrap_or("");
            let dir = Path::new(exe).parent().and_then(|p| p.to_str()).unwrap_or("");
            (!app.is_empty() && !title.is_empty()).then(|| game("sideload", app, title.to_string(), dir))
        })
        .collect()
}

/// Tous les jeux d'un dossier de configuration de Heroic.
pub fn games_in(root: &Path) -> Vec<StoreGame> {
    let mut out = Vec::new();
    if let Some(v) = read_json(&root.join("legendaryConfig").join("legendary").join("installed.json")) {
        out.extend(epic_games(&v));
    }
    if let Some(v) = read_json(&root.join("gog_store").join("installed.json")) {
        out.extend(gog_games(&v, read_json(&root.join("store_cache").join("gog_library.json")).as_ref()));
    }
    if let Some(v) = read_json(&root.join("nile_config").join("nile").join("installed.json")) {
        out.extend(amazon_games(&v, read_json(&root.join("nile_config").join("nile").join("library.json")).as_ref()));
    }
    if let Some(v) = read_json(&root.join("sideload_apps").join("library.json")) {
        out.extend(sideload_games(&v));
    }
    out
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Dossiers de configuration de Heroic présents sur cette machine (installation normale et Flatpak).
pub fn roots() -> Vec<PathBuf> {
    let home = env_path("HOME").or_else(|| env_path("USERPROFILE"));
    let mut all: Vec<PathBuf> = Vec::new();
    if let Some(p) = env_path("ORBIT_HEROIC") {
        all.push(p);
    }
    #[cfg(windows)]
    if let Some(a) = env_path("APPDATA") {
        all.push(a.join("heroic"));
    }
    #[cfg(target_os = "macos")]
    if let Some(h) = &home {
        all.push(h.join("Library").join("Application Support").join("heroic"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(c) = env_path("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config"))) {
            all.push(c.join("heroic"));
        }
        if let Some(h) = &home {
            all.push(h.join(".var").join("app").join("com.heroicgameslauncher.hgl").join("config").join("heroic"));
        }
    }
    let _ = &home;
    all.into_iter().filter(|p| p.is_dir()).collect()
}

/// Vrai si Heroic a laissé son dossier de configuration sur cette machine.
pub fn installed() -> bool {
    !roots().is_empty()
}

/// Les jeux de Heroic, sans doublon si un jeu apparaît dans deux dossiers.
pub fn scan() -> Vec<StoreGame> {
    let mut out: Vec<StoreGame> = Vec::new();
    for root in roots() {
        for g in games_in(&root) {
            if !out.iter().any(|o| o.id == g.id) {
                out.push(g);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn epic_ignore_les_extensions_et_lance_par_heroic() {
        let v = json(
            r#"{
            "Quail": {"app_name": "Quail", "title": "Among Us", "install_path": "/home/jeu/Games/Heroic/Among Us", "executable": "Among Us.exe", "is_dlc": false, "platform": "Windows"},
            "Dlc1": {"app_name": "Dlc1", "title": "Pack cosmétique", "install_path": "/x", "is_dlc": true},
            "Sans": {"install_path": "/home/jeu/Games/Heroic/Rocket League"}
        }"#,
        );
        let g = epic_games(&v);
        assert_eq!(g.len(), 2, "le DLC est écarté");
        let among = g.iter().find(|x| x.title == "Among Us").unwrap();
        assert_eq!(among.id, "heroic:legendary:Quail");
        assert_eq!(among.source, "heroic");
        assert!(matches!(&among.launch, Launch::Uri { uri } if uri == "heroic://launch/legendary/Quail"));
        let sans = g.iter().find(|x| x.id == "heroic:legendary:Sans").unwrap();
        assert_eq!(sans.title, "Rocket League", "sans titre : le nom du dossier");
    }

    #[test]
    fn gog_prend_les_titres_dans_la_bibliotheque() {
        let installed = json(r#"{"installed": [
            {"appName": "1207658695", "install_path": "C:\\Games\\Heroic\\Beneath a Steel Sky", "platform": "windows"},
            {"appName": "42", "install_path": "/home/jeu/Games/Heroic/Inconnu", "platform": "linux"}
        ]}"#);
        let library = json(r#"{"games": [{"app_name": "1207658695", "title": "Beneath a Steel Sky"}], "__timestamp.games": "x"}"#);
        let g = gog_games(&installed, Some(&library));
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].title, "Beneath a Steel Sky");
        assert!(matches!(&g[0].launch, Launch::Uri { uri } if uri == "heroic://launch/gog/1207658695"));
        assert_eq!(g[1].title, "Inconnu", "absent de la bibliothèque : le nom du dossier");
        // Sans bibliothèque du tout
        assert_eq!(gog_games(&installed, None)[0].title, "Beneath a Steel Sky", "le dossier Windows se lit aussi");
    }

    #[test]
    fn amazon_et_jeux_ajoutes_a_la_main() {
        let installed = json(r#"[{"id": "amzn1.adg.product.X", "path": "/home/jeu/Games/Heroic/Tomb", "version": "1"}]"#);
        let library = json(r#"[{"product": {"id": "amzn1.adg.product.X", "title": "Tomb Raider"}}]"#);
        let a = amazon_games(&installed, Some(&library));
        assert_eq!((a[0].title.as_str(), a[0].id.as_str()), ("Tomb Raider", "heroic:nile:amzn1.adg.product.X"));
        let side = json(r#"{"games": [
            {"app_name": "abc", "title": "Mon jeu", "runner": "sideload", "is_installed": true, "install": {"executable": "/home/jeu/jeux/mon/jeu.exe", "platform": "Windows"}},
            {"app_name": "def", "title": "Retiré", "is_installed": false, "install": {}}
        ]}"#);
        let s = sideload_games(&side);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].title.as_str(), s[0].install_dir.as_str()), ("Mon jeu", "/home/jeu/jeux/mon"));
        assert!(matches!(&s[0].launch, Launch::Uri { uri } if uri == "heroic://launch/sideload/abc"));
        // Contenus inattendus : rien, sans planter
        assert!(epic_games(&Value::Null).is_empty() && gog_games(&json("[]"), None).is_empty() && amazon_games(&json("{}"), None).is_empty() && sideload_games(&json("3")).is_empty());
    }

    #[test]
    fn lit_vraiment_un_dossier_de_heroic() {
        let root = std::env::temp_dir().join(format!("orbit-heroic-test-{}", std::process::id()));
        let w = |rel: &str, body: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        };
        w("legendaryConfig/legendary/installed.json", "\u{feff}{\"Quail\": {\"title\": \"Among Us\", \"install_path\": \"/x/Among Us\"}}");
        w("gog_store/installed.json", r#"{"installed": [{"appName": "7", "install_path": "/x/Sept"}]}"#);
        w("sideload_apps/library.json", "pas du json");
        let g = games_in(&root);
        let mut titles: Vec<&str> = g.iter().map(|x| x.title.as_str()).collect();
        titles.sort();
        assert_eq!(titles, ["Among Us", "Sept"], "un fichier abîmé est ignoré sans gêner les autres");
        let _ = std::fs::remove_dir_all(&root);
        assert!(games_in(&root).is_empty(), "dossier absent : aucun jeu");
    }
}
