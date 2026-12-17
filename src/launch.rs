//! Lancement des jeux.

use crate::model::{Game, Launch};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Ouvre une adresse (steam://…, com.epicgames.launcher://…) avec l'application associée.
fn open_uri(uri: &str) -> std::io::Result<()> {
    Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", uri])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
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
/// pour pouvoir mesurer le temps de jeu ; Steam et Epic le gèrent eux-mêmes.
pub fn launch(game: &Game) -> Result<Option<Child>, String> {
    match &game.launch {
        Launch::Steam { appid } => {
            open_uri(&format!("steam://rungameid/{appid}")).map_err(|e| e.to_string())?;
            Ok(None)
        }
        Launch::Epic { uri, .. } => {
            open_uri(uri).map_err(|e| e.to_string())?;
            Ok(None)
        }
        Launch::Exe { path, args, workdir } => {
            let dir = if workdir.is_empty() {
                std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default()
            } else {
                workdir.into()
            };
            let child = Command::new(path)
                .args(split_args(args))
                .current_dir(dir)
                .spawn()
                .map_err(|e| format!("impossible de lancer {path} : {e}"))?;
            Ok(Some(child))
        }
    }
}
