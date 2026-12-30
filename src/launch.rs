//! Lancement des jeux.

use crate::model::{Game, Launch};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Ouvre une adresse (steam://…, com.epicgames.launcher://…) avec l'application associée.
pub fn open_uri(uri: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let child = Command::new("rundll32").args(["url.dll,FileProtocolHandler", uri]).creation_flags(CREATE_NO_WINDOW).spawn();
    #[cfg(target_os = "macos")]
    let child = Command::new("open").arg(uri).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let child = Command::new("xdg-open").arg(uri).spawn();
    child.map(|_| ())
}

/// Découpe une ligne d'options en gardant les guillemets ensemble.
pub fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Lance le jeu. Renvoie le processus quand c'est un exécutable lancé directement,
/// pour pouvoir mesurer le temps de jeu ; Steam, Epic et Ubisoft le gèrent eux-mêmes.
pub fn launch(game: &Game) -> Result<Option<Child>, String> {
    match &game.launch {
        Launch::Steam { appid } => {
            open_uri(&format!("steam://rungameid/{appid}")).map_err(|e| e.to_string())?;
            Ok(None)
        }
        Launch::Epic { uri, .. } | Launch::Uri { uri } => {
            open_uri(uri).map_err(|e| e.to_string())?;
            Ok(None)
        }
        Launch::Exe { path, args, workdir } => {
            let dir = if workdir.is_empty() {
                std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default()
            } else {
                workdir.into()
            };
            // Sous macOS, un jeu est souvent un paquet .app : on le confie à `open`
            let mut cmd = if is_app_bundle(std::path::Path::new(path)) {
                let mut c = Command::new("open");
                c.arg("-W").arg(path);
                let extra = split_args(args);
                if !extra.is_empty() {
                    c.arg("--args").args(extra);
                }
                c
            } else {
                let mut c = Command::new(path);
                c.args(split_args(args));
                c
            };
            let child = cmd.current_dir(dir).spawn().map_err(|e| format!("impossible de lancer {path} : {e}"))?;
            Ok(Some(child))
        }
    }
}

/// Une application macOS (« Jeu.app ») est un dossier, mais se choisit et se lance comme un programme.
pub fn is_app_bundle(path: &std::path::Path) -> bool {
    cfg!(target_os = "macos") && path.is_dir() && path.extension().map_or(false, |e| e.eq_ignore_ascii_case("app"))
}

#[cfg(test)]
mod tests_app {
    #[test]
    fn une_app_macos_est_un_programme() {
        let base = std::env::temp_dir().join(format!("orbit-app-{}", std::process::id()));
        let app = base.join("Mon Jeu.app");
        std::fs::create_dir_all(&app).unwrap();
        assert_eq!(super::is_app_bundle(&app), cfg!(target_os = "macos"));
        assert!(!super::is_app_bundle(&base));
        std::fs::remove_dir(&app).unwrap();
        std::fs::remove_dir(&base).unwrap();
    }
}
