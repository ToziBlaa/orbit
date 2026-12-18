//! Autres lanceurs de jeux (Ubisoft Connect, GOG Galaxy) : les jeux installés sont lus dans le registre Windows,
//! en lecture seule. Sous Linux et macOS ces lanceurs n'existent pas : la liste est vide.

use crate::model::Launch;
#[cfg(windows)]
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

/// Un jeu d'un autre lanceur, prêt à entrer dans la bibliothèque.
#[derive(Debug, Clone)]
pub struct StoreGame {
    /// Identifiant stable, par exemple « ubisoft:4311 »
    pub id: String,
    pub title: String,
    /// « ubisoft » ou « gog »
    pub source: &'static str,
    pub install_dir: String,
    pub launch: Launch,
}

/// Ce que lit le registre pour un jeu GOG, avant interprétation.
#[derive(Debug, Clone, Default)]
pub struct GogRaw {
    pub game_id: String,
    pub name: String,
    pub path: String,
    pub exe: String,
    pub launch_command: String,
    pub launch_param: String,
    pub working_dir: String,
    /// Renseigné pour une extension (DLC) : l'identifiant du jeu de base
    pub depends_on: String,
}

#[cfg(windows)]
const UBISOFT_INSTALLS: &str = "SOFTWARE\\WOW6432Node\\Ubisoft\\Launcher\\Installs";
#[cfg(windows)]
const GOG_GAMES: &str = "SOFTWARE\\WOW6432Node\\GOG.com\\Games";

/// Vrai si Ubisoft Connect est installé sur cette machine.
pub fn ubisoft_installed() -> bool {
    #[cfg(windows)]
    {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\WOW6432Node\\Ubisoft\\Launcher").is_ok()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Vrai si GOG Galaxy est installé sur cette machine.
pub fn gog_installed() -> bool {
    #[cfg(windows)]
    {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\WOW6432Node\\GOG.com\\GalaxyClient").is_ok()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Tous les jeux des autres lanceurs, triés par titre.
pub fn scan() -> Vec<StoreGame> {
    #[allow(unused_mut)]
    let mut out: Vec<StoreGame> = Vec::new();
    #[cfg(windows)]
    {
        let root = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(k) = root.open_subkey(UBISOFT_INSTALLS) {
            out.extend(ubisoft_games(&read_ubisoft(&k)));
        }
        if let Ok(k) = root.open_subkey(GOG_GAMES) {
            out.extend(gog_games(&read_gog(&k)));
        }
    }
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    out
}

// ---------------------------------------------------------------- lecture du registre

/// Ubisoft Connect : une sous-clé par jeu (son numéro), avec la valeur « InstallDir ».
#[cfg(windows)]
pub(crate) fn read_ubisoft(installs: &RegKey) -> Vec<(String, String)> {
    installs
        .enum_keys()
        .flatten()
        .filter_map(|id| {
            let dir: String = installs.open_subkey(&id).ok()?.get_value("InstallDir").ok()?;
            Some((id, dir))
        })
        .collect()
}

/// GOG Galaxy : une sous-clé par jeu (son numéro), avec le nom, le dossier et la commande de lancement.
#[cfg(windows)]
pub(crate) fn read_gog(games: &RegKey) -> Vec<GogRaw> {
    games
        .enum_keys()
        .flatten()
        .filter_map(|id| {
            let k = games.open_subkey(&id).ok()?;
            let s = |name: &str| k.get_value::<String, _>(name).unwrap_or_default();
            Some(GogRaw {
                name: s("gameName"),
                path: s("path"),
                exe: s("exe"),
                launch_command: s("launchCommand"),
                launch_param: s("launchParam"),
                working_dir: s("workingDir"),
                depends_on: s("dependsOn"),
                game_id: id,
            })
        })
        .collect()
}

// ---------------------------------------------------------------- interprétation (testée sur tous les systèmes)

fn trim_quotes(s: &str) -> &str {
    s.trim().trim_matches('"')
}

/// Premier mot d'une commande : entre guillemets, ou jusqu'à « .exe » (les chemins GOG contiennent des espaces).
fn first_word(cmd: &str) -> String {
    let c = cmd.trim();
    if let Some(rest) = c.strip_prefix('"') {
        return rest.split('"').next().unwrap_or("").to_string();
    }
    match c.to_lowercase().find(".exe") {
        Some(i) => c[..i + 4].to_string(),
        None => c.split_whitespace().next().unwrap_or("").to_string(),
    }
}

/// Nom du dernier dossier d'un chemin, avec « / » ou « \ » et sans séparateur final.
fn last_dir_name(path: &str) -> String {
    path.trim().trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").trim().to_string()
}

/// Jeux Ubisoft Connect : le titre vient du nom du dossier d'installation, et un dossier qui n'existe plus est ignoré.
pub fn ubisoft_games(entries: &[(String, String)]) -> Vec<StoreGame> {
    let mut out = Vec::new();
    for (id, dir) in entries {
        let dir = dir.trim();
        let title = last_dir_name(dir);
        if title.is_empty() || !std::path::Path::new(dir).is_dir() {
            continue;
        }
        out.push(StoreGame {
            id: format!("ubisoft:{id}"),
            title,
            source: "ubisoft",
            install_dir: dir.trim_end_matches(['/', '\\']).to_string(),
            // Ubisoft Connect s'ouvre sur ce lien et démarre le jeu
            launch: Launch::Uri { uri: format!("uplay://launch/{id}/0") },
        });
    }
    out
}

/// Jeux GOG : les extensions sont ignorées, et le jeu se lance directement (sans passer par Galaxy).
pub fn gog_games(entries: &[GogRaw]) -> Vec<StoreGame> {
    let mut out = Vec::new();
    for g in entries {
        if g.name.trim().is_empty() || !g.depends_on.trim().is_empty() {
            continue;
        }
        let base = trim_quotes(&g.path);
        // Le programme est dans « exe » (chemin complet). « launchCommand » contient le programme ET ses options :
        // on ne s'en sert que si « exe » manque, et alors on n'en garde que le premier mot.
        let prog = if !trim_quotes(&g.exe).is_empty() { trim_quotes(&g.exe).to_string() } else { first_word(&g.launch_command) };
        if prog.is_empty() {
            continue;
        }
        let full = if std::path::Path::new(&prog).is_absolute() || base.is_empty() { prog } else { std::path::Path::new(base).join(&prog).to_string_lossy().into_owned() };
        if !std::path::Path::new(&full).is_file() {
            continue;
        }
        let workdir = if trim_quotes(&g.working_dir).is_empty() { base.to_string() } else { trim_quotes(&g.working_dir).to_string() };
        out.push(StoreGame {
            id: format!("gog:{}", g.game_id),
            title: g.name.trim().to_string(),
            source: "gog",
            install_dir: base.to_string(),
            launch: Launch::Exe { path: full, args: g.launch_param.trim().to_string(), workdir },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("orbit-stores-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn ubisoft_titre_depuis_le_dossier_et_lien_de_lancement() {
        let base = temp("ubi");
        let game = base.join("Trackmania");
        std::fs::create_dir_all(&game).unwrap();
        let with_slash = format!("{}/", game.to_string_lossy().replace('\\', "/"));
        let gone = base.join("Disparu").to_string_lossy().into_owned();
        let games = ubisoft_games(&[("5595".into(), with_slash), ("1234".into(), gone)]);
        assert_eq!(games.len(), 1, "le dossier disparu est ignoré");
        assert_eq!(games[0].id, "ubisoft:5595");
        assert_eq!(games[0].title, "Trackmania");
        assert!(!games[0].install_dir.ends_with('/'));
        match &games[0].launch {
            Launch::Uri { uri } => assert_eq!(uri, "uplay://launch/5595/0"),
            other => panic!("lancement inattendu : {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn gog_ignore_les_extensions_et_lance_le_programme_directement() {
        let base = temp("gog");
        let exe = base.join("TitanSouls.exe");
        std::fs::write(&exe, b"x").unwrap();
        let dir = base.to_string_lossy().into_owned();
        let main = GogRaw {
            game_id: "1207658919".into(),
            name: "Titan Souls".into(),
            path: dir.clone(),
            exe: exe.to_string_lossy().into_owned(),
            // Format réel relevé chez GOG : le programme suivi de ses options
            launch_command: format!("{} -windowed", exe.to_string_lossy()),
            launch_param: "-windowed".into(),
            ..Default::default()
        };
        // Programme donné seulement en relatif, dossier de travail précisé
        // Sans « exe », on retrouve le programme dans « launchCommand » (chemin avec espaces, puis options)
        let spaced = base.join("Mon Jeu");
        std::fs::create_dir_all(&spaced).unwrap();
        let spaced_exe = spaced.join("jeu.exe");
        std::fs::write(&spaced_exe, b"x").unwrap();
        let only_command = GogRaw { game_id: "45".into(), name: "Commande seule".into(), path: spaced.to_string_lossy().into_owned(), launch_command: format!("{} --fast", spaced_exe.to_string_lossy()), ..Default::default() };
        let relative = GogRaw { game_id: "42".into(), name: "Autre".into(), path: dir.clone(), exe: "TitanSouls.exe".into(), working_dir: dir.clone(), ..Default::default() };
        let dlc = GogRaw { game_id: "43".into(), name: "Titan Souls : bande-son".into(), path: dir.clone(), exe: "TitanSouls.exe".into(), depends_on: "1207658919".into(), ..Default::default() };
        let missing = GogRaw { game_id: "44".into(), name: "Introuvable".into(), path: dir.clone(), exe: "absent.exe".into(), ..Default::default() };
        let games = gog_games(&[main, relative, dlc, missing, only_command]);
        assert_eq!(games.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["Titan Souls", "Autre", "Commande seule"]);
        match &games[2].launch {
            Launch::Exe { path, args, .. } => {
                assert_eq!(std::path::Path::new(path), spaced_exe.as_path());
                assert_eq!(args, "", "les options de launchCommand ne sont pas prises pour un chemin");
            }
            other => panic!("lancement inattendu : {other:?}"),
        }
        match &games[0].launch {
            Launch::Exe { path, args, workdir } => {
                assert_eq!(std::path::Path::new(path), exe.as_path());
                assert_eq!(args, "-windowed");
                assert_eq!(std::path::Path::new(workdir), base.as_path(), "sans dossier de travail, celui du jeu");
            }
            other => panic!("lancement inattendu : {other:?}"),
        }
        match &games[1].launch {
            Launch::Exe { path, .. } => assert_eq!(std::path::Path::new(path), exe.as_path(), "chemin relatif complété"),
            other => panic!("lancement inattendu : {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Vrai test sur le registre Windows : on écrit des clés au même format que celles des lanceurs, dans une zone
    /// de test de l'utilisateur courant (aucun droit d'administrateur), puis on les relit avec le vrai code.
    #[cfg(windows)]
    #[test]
    fn lit_vraiment_le_registre() {
        use winreg::enums::HKEY_CURRENT_USER;
        let base = temp("reg");
        let game = base.join("Brawlhalla");
        std::fs::create_dir_all(&game).unwrap();
        let exe = game.join("Brawlhalla.exe");
        std::fs::write(&exe, b"x").unwrap();

        let root_name = format!("Software\\OrbitTest-{}", std::process::id());
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (root, _) = hkcu.create_subkey(&root_name).unwrap();
        // Ubisoft
        let (installs, _) = root.create_subkey("Ubisoft\\Launcher\\Installs").unwrap();
        let (k, _) = installs.create_subkey("7013").unwrap();
        k.set_value("InstallDir", &format!("{}/", game.to_string_lossy().replace('\\', "/"))).unwrap();
        // GOG
        let (gogs, _) = root.create_subkey("GOG.com\\Games").unwrap();
        let (g, _) = gogs.create_subkey("1448299914").unwrap();
        g.set_value("gameName", &"Brawlhalla GOG").unwrap();
        g.set_value("path", &game.to_string_lossy().as_ref()).unwrap();
        g.set_value("exe", &exe.to_string_lossy().as_ref()).unwrap();
        g.set_value("launchParam", &"-windowed").unwrap();
        let (d, _) = gogs.create_subkey("1448299915").unwrap();
        d.set_value("gameName", &"Extension").unwrap();
        d.set_value("dependsOn", &"1448299914").unwrap();

        let ubi = ubisoft_games(&read_ubisoft(&root.open_subkey("Ubisoft\\Launcher\\Installs").unwrap()));
        let gog = gog_games(&read_gog(&root.open_subkey("GOG.com\\Games").unwrap()));
        let _ = hkcu.delete_subkey_all(&root_name);
        let _ = std::fs::remove_dir_all(&base);

        assert_eq!(ubi.len(), 1);
        assert_eq!((ubi[0].id.as_str(), ubi[0].title.as_str()), ("ubisoft:7013", "Brawlhalla"));
        assert_eq!(gog.len(), 1, "l'extension est ignorée");
        assert_eq!((gog[0].id.as_str(), gog[0].title.as_str()), ("gog:1448299914", "Brawlhalla GOG"));
    }
}
