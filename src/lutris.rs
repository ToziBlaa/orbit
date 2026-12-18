//! Lutris (Linux) : jeux installés dans sa bibliothèque.
//!
//! Lutris range ses jeux dans une base SQLite, `pga.db` (table `games`, schéma relevé en
//! installant Lutris 0.5.14 et en créant des jeux avec son propre code). Orbit ouvre cette base
//! en lecture seule, ne garde que les jeux installés et non masqués, puis lance chaque jeu par
//! le lien `lutris:rungameid/<numéro>`. Les jeux dont l'exécuteur est Steam sont ignorés, car
//! Orbit les lit déjà dans Steam.

use crate::model::Launch;
use crate::stores::StoreGame;

/// Une ligne de la table `games`, avant interprétation.
#[derive(Debug, Clone, Default)]
pub struct LutrisRow {
    pub id: i64,
    pub name: String,
    pub runner: String,
    pub directory: String,
    pub installed: bool,
    pub hidden: bool,
}

/// Interprète les lignes de la table `games`.
pub fn games(rows: &[LutrisRow]) -> Vec<StoreGame> {
    rows.iter()
        .filter(|r| r.installed && !r.hidden && !r.name.trim().is_empty() && r.runner != "steam")
        .map(|r| StoreGame {
            id: format!("lutris:{}", r.id),
            title: r.name.trim().to_string(),
            source: "lutris",
            install_dir: r.directory.clone(),
            launch: Launch::Uri { uri: format!("lutris:rungameid/{}", r.id) },
        })
        .collect()
}

#[cfg(target_os = "linux")]
mod db {
    use super::LutrisRow;
    use std::path::PathBuf;

    /// Emplacements possibles de la base : installation normale, puis Flatpak.
    pub fn candidates() -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
        let data = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".local").join("share")));
        let mut all = Vec::new();
        if let Some(p) = std::env::var_os("ORBIT_LUTRIS").filter(|v| !v.is_empty()) {
            all.push(PathBuf::from(p));
        }
        if let Some(d) = data {
            all.push(d.join("lutris").join("pga.db"));
        }
        if let Some(h) = home {
            all.push(h.join(".var").join("app").join("net.lutris.Lutris").join("data").join("lutris").join("pga.db"));
        }
        all.into_iter().filter(|p| p.is_file()).collect()
    }

    /// Lit la table `games` en lecture seule (Lutris peut être ouvert en même temps).
    pub fn read(path: &std::path::Path) -> Vec<LutrisRow> {
        use rusqlite::{Connection, OpenFlags};
        let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else { return Vec::new() };
        let _ = conn.busy_timeout(std::time::Duration::from_millis(1500));
        let Ok(mut stmt) = conn.prepare("SELECT id, name, runner, directory, installed, hidden FROM games") else { return Vec::new() };
        let rows = stmt.query_map([], |r| {
            Ok(LutrisRow {
                id: r.get(0)?,
                name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                runner: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                directory: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                installed: r.get::<_, Option<i64>>(4)?.unwrap_or(0) != 0,
                hidden: r.get::<_, Option<i64>>(5)?.unwrap_or(0) != 0,
            })
        });
        match rows {
            Ok(it) => it.filter_map(|r| r.ok()).collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// Vrai si Lutris a une bibliothèque sur cette machine (Linux seulement).
pub fn installed() -> bool {
    #[cfg(target_os = "linux")]
    {
        !db::candidates().is_empty()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Les jeux installés de Lutris (vide hors Linux).
pub fn scan() -> Vec<StoreGame> {
    #[cfg(target_os = "linux")]
    {
        let mut out: Vec<StoreGame> = Vec::new();
        for path in db::candidates() {
            for g in games(&db::read(&path)) {
                if !out.iter().any(|o| o.id == g.id) {
                    out.push(g);
                }
            }
        }
        out
    }
    #[cfg(not(target_os = "linux"))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: i64, name: &str, runner: &str, installed: bool, hidden: bool) -> LutrisRow {
        LutrisRow { id, name: name.into(), runner: runner.into(), directory: "/opt/jeux".into(), installed, hidden }
    }

    #[test]
    fn garde_les_jeux_installes_visibles_et_hors_steam() {
        let g = games(&[
            row(1, "Test Orbit Lutris", "linux", true, false),
            row(2, "Pas installé", "wine", false, false),
            row(3, "Caché", "linux", true, true),
            row(4, "Via Steam", "steam", true, false),
            row(5, "   ", "linux", true, false),
        ]);
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].id.as_str(), g[0].title.as_str(), g[0].source), ("lutris:1", "Test Orbit Lutris", "lutris"));
        assert!(matches!(&g[0].launch, Launch::Uri { uri } if uri == "lutris:rungameid/1"));
    }

    /// Crée une base avec le vrai schéma de Lutris 0.5.14 et la lit avec le vrai code.
    #[cfg(target_os = "linux")]
    #[test]
    fn lit_vraiment_une_base_lutris() {
        let path = std::env::temp_dir().join(format!("orbit-lutris-test-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let c = rusqlite::Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT, installer_slug TEXT, parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT, directory TEXT, updated DATETIME, lastplayed INTEGER, installed INTEGER, installed_at INTEGER, year INTEGER, configpath TEXT, has_custom_banner INTEGER, has_custom_icon INTEGER, has_custom_coverart_big INTEGER, playtime REAL, hidden INTEGER, service TEXT, service_id TEXT, discord_id TEXT);
                 INSERT INTO games (id, name, slug, platform, runner, directory, installed, configpath) VALUES (1, 'Test Orbit Lutris', 'test-orbit-lutris', 'Linux', 'linux', '/opt/jeux/test', 1, 'test-orbit-lutris-1700000000');
                 INSERT INTO games (id, name, slug, runner, installed) VALUES (2, 'Jeu Non Installe', 'jeu-non-installe', 'wine', 0);
                 INSERT INTO games (id, name, runner, installed, hidden) VALUES (3, 'Masqué', 'wine', 1, 1);",
            )
            .unwrap();
        }
        let found = games(&db::read(&path));
        let _ = std::fs::remove_file(&path);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].install_dir.as_str()), ("Test Orbit Lutris", "/opt/jeux/test"));
        assert!(db::read(std::path::Path::new("/nexiste/pas.db")).is_empty());
    }
}
