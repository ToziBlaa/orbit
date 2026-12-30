//! Mises à jour d'Orbit.
//!
//! - On interroge les versions publiées du dépôt GitHub public (aucune clé, aucun compte).
//! - Si une version plus récente existe, elle est téléchargée en arrière-plan dans `data/update`,
//!   après contrôle de sa taille et de son empreinte SHA-256 quand GitHub la fournit.
//! - Elle est installée au lancement suivant : l'exécutable en cours est renommé en `.old`,
//!   le nouveau prend sa place, puis Orbit se relance. Rien ne change pendant qu'on joue.
//!
//! Remplacement automatique : Windows (`Orbit.exe`) et Linux (AppImage). Ailleurs (macOS, paquets
//! .deb ou Arch), Orbit signale la nouvelle version et ouvre sa page de téléchargement.

use crate::paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const REPO: &str = "ToziBlaa/orbit";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Ce que l'interface sait des mises à jour.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct UpdateInfo {
    pub current: String,
    /// Dernière version connue (vide tant qu'on n'a pas pu la lire)
    pub latest: String,
    pub available: bool,
    /// Téléchargée : s'installera au prochain lancement
    pub ready: bool,
    /// Vrai si Orbit sait se remplacer lui-même sur cette machine
    pub can_self_update: bool,
    /// Page de la version sur GitHub
    pub url: String,
    pub notes: String,
    pub checked_at: u64,
    pub error: String,
}

struct Asset {
    name: String,
    url: String,
    size: u64,
    sha256: Option<String>,
}

pub struct Remote {
    pub info: UpdateInfo,
    asset: Option<Asset>,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    version: String,
    file: String,
}

/// Nom du fichier de la version publiée qui correspond à cette machine, s'il peut remplacer l'actuel.
pub fn asset_name() -> Option<&'static str> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("Orbit-windows-x64.exe")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) && std::env::var_os("APPIMAGE").is_some() {
        Some("Orbit-linux-x86_64.AppImage")
    } else {
        None
    }
}

/// Fichier à remplacer : l'exécutable, ou l'AppImage sous Linux.
fn target_path() -> Option<PathBuf> {
    asset_name()?;
    if cfg!(target_os = "linux") {
        std::env::var_os("APPIMAGE").map(PathBuf::from)
    } else {
        std::env::current_exe().ok()
    }
}

fn old_path(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    target.with_file_name(name)
}

fn update_dir() -> PathBuf {
    paths::data_dir().join("update")
}

fn pending_file() -> PathBuf {
    update_dir().join("pending.json")
}

fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut it = core.split('.');
    let a = it.next()?.parse().ok()?;
    let b = it.next().unwrap_or("0").parse().ok()?;
    let c = it.next().unwrap_or("0").parse().ok()?;
    Some((a, b, c))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn agent(secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(secs)))
        .user_agent(format!("OrbitLauncher/{CURRENT}"))
        .build()
        .into()
}

/// Informations de départ : version actuelle et éventuelle mise à jour déjà téléchargée.
pub fn initial() -> UpdateInfo {
    let mut info = UpdateInfo { current: CURRENT.into(), can_self_update: asset_name().is_some(), ..Default::default() };
    if let Some(p) = pending() {
        info.latest = p.version;
        info.available = true;
        info.ready = true;
    }
    info
}

/// Demande à GitHub la dernière version publiée.
pub fn check_remote() -> Result<Remote, String> {
    let mut info = UpdateInfo { current: CURRENT.into(), can_self_update: asset_name().is_some(), ..Default::default() };
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let text = match agent(20).get(&url).header("Accept", "application/vnd.github+json").call() {
        Ok(mut r) => r.body_mut().read_to_string().map_err(|e| format!("réponse illisible ({e})"))?,
        // Pas encore de version publiée : rien à faire
        Err(ureq::Error::StatusCode(404)) => {
            info.latest = CURRENT.into();
            return Ok(Remote { info, asset: None });
        }
        Err(e) => return Err(format!("GitHub est injoignable ({e})")),
    };
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("réponse inattendue ({e})"))?;
    info.latest = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    info.url = v["html_url"].as_str().unwrap_or("").to_string();
    info.notes = v["body"].as_str().unwrap_or("").chars().take(600).collect();
    info.available = is_newer(&info.latest, CURRENT);
    let wanted = asset_name();
    let asset = v["assets"].as_array().and_then(|list| {
        list.iter().find(|a| Some(a["name"].as_str().unwrap_or("")) == wanted).map(|a| Asset {
            name: a["name"].as_str().unwrap_or("").to_string(),
            url: a["browser_download_url"].as_str().unwrap_or("").to_string(),
            size: a["size"].as_u64().unwrap_or(0),
            sha256: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|s| s.to_lowercase()),
        })
    });
    Ok(Remote { info, asset })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Télécharge la version trouvée et la prépare pour le prochain lancement.
pub fn download(remote: &Remote) -> Result<(), String> {
    let asset = remote.asset.as_ref().ok_or("aucun fichier pour cette machine dans la version publiée")?;
    // L'adresse doit rester sur GitHub
    if !asset.url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) {
        return Err("adresse de téléchargement inattendue".into());
    }
    let dir = update_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("dossier de mise à jour impossible ({e})"))?;
    let dest = dir.join(&asset.name);
    let part = dir.join(format!("{}.part", asset.name));

    let mut resp = agent(900).get(&asset.url).call().map_err(|e| format!("téléchargement impossible ({e})"))?;
    let mut reader = resp.body_mut().as_reader();
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut total = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("téléchargement interrompu ({e})"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        total += n as u64;
    }
    drop(file);

    let bad = (asset.size > 0 && total != asset.size) || asset.sha256.as_ref().map_or(false, |want| *want != hex(&hasher.finalize()));
    if bad || total < 100_000 {
        let _ = std::fs::remove_file(&part);
        return Err("le fichier téléchargé est incomplet ou altéré".into());
    }
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    let pending = Pending { version: remote.info.latest.clone(), file: asset.name.clone() };
    std::fs::write(pending_file(), serde_json::to_vec(&pending).unwrap_or_default()).map_err(|e| e.to_string())
}

fn pending() -> Option<Pending> {
    let p: Pending = serde_json::from_str(&std::fs::read_to_string(pending_file()).ok()?).ok()?;
    (is_newer(&p.version, CURRENT) && update_dir().join(&p.file).is_file()).then_some(p)
}

fn clear_pending() {
    let _ = std::fs::remove_dir_all(update_dir());
}

/// Remplace `target` par `new`, en gardant l'ancien en `.old` le temps de s'assurer que tout va bien.
fn install(target: &Path, new: &Path) -> std::io::Result<()> {
    let old = old_path(target);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(target, &old)?;
    if let Err(e) = std::fs::copy(new, target) {
        let _ = std::fs::remove_file(target);
        let _ = std::fs::rename(&old, target);
        return Err(e);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(target, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// À appeler tout au début du lancement : installe la mise à jour téléchargée et relance Orbit.
/// Renvoie vrai si une nouvelle version vient d'être lancée, auquel cas il faut quitter.
pub fn apply_pending() -> bool {
    let (Some(p), Some(target)) = (pending(), target_path()) else { return false };
    let file = update_dir().join(&p.file);
    let done = install(&target, &file).is_ok();
    clear_pending();
    done && std::process::Command::new(&target).spawn().is_ok()
}

/// Supprime l'ancienne version laissée par la dernière mise à jour.
/// Renvoie vrai s'il y en avait une : Orbit sort alors tout juste d'une mise à jour.
pub fn cleanup_old() -> bool {
    let Some(old) = target_path().map(|t| old_path(&t)) else { return false };
    let existed = old.is_file();
    let _ = std::fs::remove_file(old);
    existed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_les_versions() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("n'importe quoi", "0.1.0"));
    }

    #[test]
    fn remplace_un_fichier_en_gardant_l_ancien() {
        let dir = std::env::temp_dir().join(format!("orbit-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (target, new) = (dir.join("Orbit.exe"), dir.join("nouveau.bin"));
        std::fs::write(&target, b"ancien").unwrap();
        std::fs::write(&new, b"nouveau").unwrap();
        install(&target, &new).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"nouveau");
        assert_eq!(std::fs::read(old_path(&target)).unwrap(), b"ancien");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
