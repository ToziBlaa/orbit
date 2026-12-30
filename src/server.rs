//! Petit serveur local : sert l'interface et l'API JSON.
//! La fenêtre l'affiche, et en mode navigateur (`orbit-cli serve`) on peut aussi l'ouvrir dans un navigateur.

use crate::app::{App, WindowCmd};
use crate::model::Candidate;
use crate::{meta, paths};
use include_dir::{include_dir, Dir};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};

static UI: Dir = include_dir!("$CARGO_MANIFEST_DIR/ui");

enum Resp {
    Json(u16, Value),
    Bytes(&'static str, Vec<u8>),
    NotFound,
}

/// Démarre le serveur sur 127.0.0.1 (port 0 = au choix) et renvoie son adresse.
pub fn start(app: Arc<App>, port: u16) -> Result<String, String> {
    let server = Server::http(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let addr = server.server_addr().to_ip().ok_or("adresse introuvable")?;
    app.check_at_start();
    let port = addr.port();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let app = app.clone();
            std::thread::spawn(move || handle(app, req, port));
        }
    });
    Ok(format!("http://{addr}"))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query_param(query: &str, key: &str) -> String {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| percent_decode(v))
        .unwrap_or_default()
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

fn static_file(path: &str) -> Resp {
    let rel = path.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    if rel.contains("..") {
        return Resp::NotFound;
    }
    let ct = content_type(rel);
    // ORBIT_UI : lit l'interface depuis le disque (pratique pour la retoucher sans recompiler)
    if let Ok(dir) = std::env::var("ORBIT_UI") {
        return std::fs::read(std::path::Path::new(&dir).join(rel)).map(|b| Resp::Bytes(ct, b)).unwrap_or(Resp::NotFound);
    }
    UI.get_file(rel).map(|f| Resp::Bytes(ct, f.contents().to_vec())).unwrap_or(Resp::NotFound)
}

/// Sons personnels : un fichier posé dans `data/sounds` remplace celui de l'interface.
/// Ils restent sur la machine et survivent aux mises à jour.
fn sound_file(path: &str) -> Resp {
    let name = path.trim_start_matches("/sounds/");
    if name.ends_with(".wav") && !name.contains(['/', '\\']) && !name.contains("..") {
        if let Ok(b) = std::fs::read(paths::data_dir().join("sounds").join(name)) {
            return Resp::Bytes(content_type(name), b);
        }
    }
    static_file(path)
}

fn art_file(path: &str) -> Resp {
    // /art/<id>/<fichier>
    let parts: Vec<&str> = path.trim_start_matches("/art/").split('/').collect();
    if parts.len() != 2 || parts.iter().any(|p| p.contains("..") || p.contains('\\') || p.is_empty()) {
        return Resp::NotFound;
    }
    match std::fs::read(paths::art_dir().join(parts[0]).join(parts[1])) {
        Ok(b) => Resp::Bytes(content_type(parts[1]), b),
        Err(_) => Resp::NotFound,
    }
}

/// Vrai pour un fichier qu'on peut choisir comme jeu : .exe, et sous Linux/macOS les programmes
/// (droit d'exécution), AppImage, scripts et paquets .app.
fn is_launchable(path: &std::path::Path, name: &str, is_dir: bool) -> bool {
    let lower = name.to_lowercase();
    if is_dir {
        return cfg!(target_os = "macos") && lower.ends_with(".app");
    }
    if lower.ends_with(".exe") {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if lower.ends_with(".appimage") || lower.ends_with(".sh") {
            return true;
        }
        return path.metadata().map_or(false, |m| m.permissions().mode() & 0o111 != 0) && !lower.contains('.');
    }
    #[allow(unreachable_code)]
    {
        let _ = path;
        false
    }
}

/// Points de départ du navigateur de fichiers.
fn fs_roots() -> Vec<Value> {
    let mut entries = Vec::new();
    let mut add = |label: &str, p: &std::path::Path| {
        if p.is_dir() {
            entries.push(json!({ "name": label, "path": p.to_string_lossy(), "kind": "dir" }));
        }
    };
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok().map(std::path::PathBuf::from);
    if let Some(home) = &home {
        add("Dossier personnel", home);
        for (label, sub) in [("Bureau", "Desktop"), ("Téléchargements", "Downloads"), ("Jeux", "Games")] {
            add(label, &home.join(sub));
        }
    }
    #[cfg(windows)]
    for c in 'A'..='Z' {
        let p = format!("{c}:\\");
        add(&format!("Disque {c}:"), std::path::Path::new(&p));
    }
    #[cfg(not(windows))]
    {
        add("Système de fichiers", std::path::Path::new("/"));
        if cfg!(target_os = "macos") {
            add("Applications", std::path::Path::new("/Applications"));
            add("Volumes", std::path::Path::new("/Volumes"));
        } else {
            let user = std::env::var("USER").unwrap_or_default();
            for base in [format!("/media/{user}"), format!("/run/media/{user}"), "/mnt".to_string()] {
                add(&format!("Disques ({base})"), std::path::Path::new(&base));
            }
        }
    }
    entries
}

/// Chemin tel que tapé ou collé : guillemets de « Copier en tant que chemin », "D:" sans barre.
fn clean_path(raw: &str) -> String {
    let p = raw.trim().trim_matches('"').trim();
    if cfg!(windows) && p.len() == 2 && p.ends_with(':') {
        return format!("{p}\\");
    }
    p.to_string()
}

/// Contenu d'un dossier : sous-dossiers et programmes, pour choisir un jeu à la manette.
/// Si le chemin désigne directement un programme, il est renvoyé dans `file`.
fn list_fs(raw: &str) -> Result<Value, &'static str> {
    let path = clean_path(raw);
    let path = path.as_str();
    if path.is_empty() {
        return Ok(json!({ "path": "", "parent": null, "entries": fs_roots(), "places": fs_roots() }));
    }
    let dir = std::path::Path::new(path);
    // Une application macOS est un dossier : un chemin tapé la choisit au lieu d'ouvrir son contenu
    if !dir.is_dir() || crate::launch::is_app_bundle(dir) {
        let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        return match () {
            _ if !dir.exists() => Err("Ce chemin n'existe pas"),
            _ if is_launchable(dir, &name, dir.is_dir()) => Ok(json!({ "file": path })),
            _ => Err("Ce fichier n'est pas un programme"),
        };
    }
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let meta = e.metadata().ok();
            // Comme l'Explorateur : les dossiers protégés de Windows (cachés ET système) ne sont pas listés
            #[cfg(windows)]
            if meta.as_ref().map_or(false, |m| std::os::windows::fs::MetadataExt::file_attributes(m) & 0x6 == 0x6) {
                continue;
            }
            let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            let size = meta.as_ref().map_or(0, |m| m.len());
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('$') || name.starts_with('.') {
                continue;
            }
            let p = e.path();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false) || (e.file_type().map(|t| t.is_symlink()).unwrap_or(false) && p.is_dir());
            if is_launchable(&p, &name, is_dir) {
                files.push(json!({ "name": name, "path": p.to_string_lossy(), "kind": "exe", "modified": modified, "size": size }));
            } else if is_dir {
                dirs.push(json!({ "name": name, "path": p.to_string_lossy(), "kind": "dir", "modified": modified }));
            } else {
                continue;
            }
        }
    }
    let by_name = |a: &Value, b: &Value| a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase());
    dirs.sort_by(by_name);
    files.sort_by(by_name);
    dirs.extend(files);
    // Au-dessus d'une racine (disque, ou "/"), on revient à la liste des points de départ
    let parent = match dir.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_string_lossy().to_string(),
        _ => String::new(),
    };
    Ok(json!({ "path": path, "parent": parent, "entries": dirs, "places": fs_roots() }))
}

fn err(msg: impl Into<String>) -> Resp {
    Resp::Json(400, json!({ "error": msg.into() }))
}

fn ok(v: Value) -> Resp {
    Resp::Json(200, v)
}

fn candidate_of(v: &Value) -> Option<Candidate> {
    serde_json::from_value(v.clone()).ok()
}

fn route(app: &Arc<App>, method: &Method, path: &str, query: &str, body: &str) -> Resp {
    if *method == Method::Get {
        return match path {
            "/api/state" => ok(serde_json::to_value(app.state()).unwrap_or(Value::Null)),
            "/api/fs" => match list_fs(&query_param(query, "path")) {
                Ok(v) => ok(v),
                Err(e) => err(e),
            },
            "/api/ping" => ok(json!({ "ok": true })),
            "/api/battery" => ok(match crate::battery::read() {
                Some(b) => json!({ "present": true, "percent": b.percent, "charging": b.charging, "plugged": b.plugged }),
                None => json!({ "present": false }),
            }),
            p if p.starts_with("/api/") => Resp::NotFound,
            p if p.starts_with("/art/") => art_file(p),
            p if p.starts_with("/sounds/") => sound_file(p),
            p => static_file(p),
        };
    }
    if *method != Method::Post {
        return Resp::NotFound;
    }
    let b: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let s = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match path {
        "/api/scan" => {
            app.scan_in_background();
            ok(json!({ "started": true }))
        }
        "/api/launch" => match app.launch(&s("id")) {
            Ok(()) => ok(json!({ "ok": true })),
            Err(e) => err(e),
        },
        "/api/favorite" => {
            app.toggle_favorite(&s("id"));
            ok(json!({ "ok": true }))
        }
        "/api/remove" => {
            app.remove(&s("id"));
            ok(json!({ "ok": true }))
        }
        "/api/edit" => {
            let args = b.get("args").and_then(|v| v.as_str()).map(String::from);
            let title = b.get("title").and_then(|v| v.as_str()).map(String::from);
            app.edit(&s("id"), title, args);
            ok(json!({ "ok": true }))
        }
        "/api/search" => {
            let title = s("title");
            if title.trim().is_empty() {
                return err("titre vide");
            }
            ok(json!({ "candidates": meta::search(title.trim()) }))
        }
        "/api/inspect" => {
            let path = s("path");
            if !std::path::Path::new(&path).exists() {
                return err("ce fichier n'existe pas");
            }
            let guess = meta::guess_title(&path);
            ok(json!({ "path": path, "title": guess, "candidates": meta::search(&guess) }))
        }
        "/api/apply" => match b.get("candidate").and_then(candidate_of) {
            Some(c) => match app.apply(&s("id"), &c) {
                Some(g) => ok(serde_json::to_value(g).unwrap_or(Value::Null)),
                None => err("jeu inconnu"),
            },
            None => err("résultat invalide"),
        },
        "/api/add" => {
            let cand = b.get("candidate").and_then(candidate_of);
            match app.add_custom(&s("path"), &s("title"), &s("args"), cand) {
                Ok(g) => ok(serde_json::to_value(g).unwrap_or(Value::Null)),
                Err(e) => err(e),
            }
        }
        "/api/fullscreen" => {
            app.set_fullscreen(b.get("on").and_then(|v| v.as_bool()).unwrap_or(true));
            ok(json!({ "ok": true }))
        }
        "/api/sounds" => {
            app.set_sounds(b.get("on").and_then(|v| v.as_bool()).unwrap_or(true));
            ok(json!({ "ok": true }))
        }
        "/api/igdb" => match app.set_igdb(&s("client_id"), &s("client_secret")) {
            Ok(()) => ok(json!({ "ok": true })),
            Err(e) => err(e),
        },
        "/api/splash" => {
            app.set_splash(b.get("on").and_then(|v| v.as_bool()).unwrap_or(true));
            ok(json!({ "ok": true }))
        }
        "/api/autoupdate" => {
            app.set_auto_update(b.get("on").and_then(|v| v.as_bool()).unwrap_or(true));
            ok(json!({ "ok": true }))
        }
        "/api/update/skip" => {
            app.set_skip_version(b.get("version").and_then(|v| v.as_str()).unwrap_or(""));
            ok(json!({ "ok": true }))
        }
        "/api/update/check" => {
            app.check_updates(true);
            ok(json!({ "started": true }))
        }
        "/api/update/apply" => ok(json!({ "ok": app.apply_update() })),
        "/api/update/open" => {
            // Seulement la page des versions du dépôt d'Orbit
            let url = app.update_url();
            if url.starts_with(&format!("https://github.com/{}/", orbit_repo())) {
                let _ = crate::launch::open_uri(&url);
            }
            ok(json!({ "ok": true }))
        }
        "/api/quit" => {
            app.window_cmd(WindowCmd::Quit);
            ok(json!({ "ok": true }))
        }
        _ => Resp::NotFound,
    }
}

/// Seule l'interface d'Orbit peut parler au serveur. Sans ce contrôle, un site web ouvert dans un navigateur
/// pourrait lui envoyer des ordres (ajouter puis lancer un programme) : `Origin` trahit une page d'ailleurs,
/// `Host` un nom de domaine détourné vers 127.0.0.1.
fn from_orbit(host: Option<&str>, origin: Option<&str>, port: u16) -> bool {
    let local = |h: &str| h == format!("127.0.0.1:{port}") || h == format!("localhost:{port}");
    host.map_or(false, local) && origin.map_or(true, |o| o.strip_prefix("http://").map_or(false, local))
}

fn handle(app: Arc<App>, mut req: Request, port: u16) {
    let value = |name: &'static str| req.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.to_string());
    let (host, origin) = (value("Host"), value("Origin"));
    if !from_orbit(host.as_deref(), origin.as_deref(), port) {
        eprintln!("requête refusée : {} {} (Host {host:?}, Origin {origin:?})", req.method(), req.url());
        let _ = req.respond(Response::from_string("refusé").with_status_code(403));
        return;
    }
    let method = req.method().clone();
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
    let mut body = String::new();
    if method == Method::Post {
        let _ = req.as_reader().take(1 << 20).read_to_string(&mut body);
    }
    let resp = route(&app, &method, path, query, &body);
    let header = |k: &str, v: &str| Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap();
    let _ = match resp {
        Resp::Json(code, v) => req.respond(
            Response::from_string(v.to_string())
                .with_status_code(code)
                .with_header(header("Content-Type", "application/json"))
                .with_header(header("Cache-Control", "no-store")),
        ),
        Resp::Bytes(ct, bytes) => req.respond(Response::from_data(bytes).with_header(header("Content-Type", ct)).with_header(header("Cache-Control", "no-cache"))),
        Resp::NotFound => req.respond(Response::from_string("introuvable").with_status_code(404)),
    };
}

fn orbit_repo() -> &'static str {
    crate::updater::REPO
}

#[cfg(test)]
mod tests_origine {
    use super::from_orbit;

    #[test]
    fn seule_l_interface_parle_au_serveur() {
        assert!(from_orbit(Some("127.0.0.1:7777"), None, 7777));
        assert!(from_orbit(Some("127.0.0.1:7777"), Some("http://127.0.0.1:7777"), 7777));
        assert!(from_orbit(Some("localhost:7777"), Some("http://localhost:7777"), 7777));
        // Un autre site, un nom détourné, une page sans origine, pas d'en-tête Host
        assert!(!from_orbit(Some("127.0.0.1:7777"), Some("https://exemple.test"), 7777));
        assert!(!from_orbit(Some("exemple.test:7777"), Some("http://exemple.test:7777"), 7777));
        assert!(!from_orbit(Some("127.0.0.1:7777"), Some("null"), 7777));
        assert!(!from_orbit(None, None, 7777));
    }
}
