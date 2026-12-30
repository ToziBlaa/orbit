//! État du launcher : bibliothèque, réglages, analyse des jeux installés.

use crate::model::*;
use crate::{epic, heroic, igdb, launch, lutris, meta, paths, steam, stores, updater};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

/// Ordres adressés à la fenêtre (le moteur n'y touche pas directement).
pub enum WindowCmd {
    Fullscreen(bool),
    Quit,
}

pub struct App {
    lib: Mutex<Library>,
    settings: Mutex<Settings>,
    scanning: AtomicBool,
    enriching: AtomicUsize,
    window: Mutex<Option<Sender<WindowCmd>>>,
    update: Mutex<updater::UpdateInfo>,
    update_checking: AtomicBool,
    update_started: AtomicBool,
}

#[derive(Serialize)]
pub struct GameView {
    #[serde(flatten)]
    game: Game,
    safe_id: String,
}

#[derive(Serialize)]
pub struct StateView {
    games: Vec<GameView>,
    scanning: bool,
    enriching: usize,
    settings: Settings,
    steam_found: bool,
    epic_found: bool,
    ubisoft_found: bool,
    gog_found: bool,
    ea_found: bool,
    heroic_found: bool,
    lutris_found: bool,
    update: updater::UpdateInfo,
    update_checking: bool,
    igdb: igdb::Status,
}

/// Vrai pour un jeu GOG qui n'a pas de jaquette et dont la fiche ne vient pas de GOG.
fn needs_gog_art(g: &Game) -> bool {
    g.source == "gog" && g.meta.provider != "gog" && !g.meta.art.cover
}

/// Lit un fichier de données. S'il est illisible (abîmé, ou écrit par une version plus récente), on en garde
/// une copie avant de repartir de zéro : il serait sinon écrasé à la prochaine sauvegarde.
fn read_or_keep<T: serde::de::DeserializeOwned + Default>(path: &std::path::Path) -> T {
    let Ok(bytes) = std::fs::read(path) else { return T::default() };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let _ = std::fs::write(path.with_file_name(format!("{name}.illisible-{}", paths::now())), &bytes);
        T::default()
    })
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

impl App {
    pub fn new() -> Arc<App> {
        let lib = read_or_keep(&paths::library_file());
        let mut settings: crate::model::Settings = read_or_keep(&paths::settings_file());
        // Avant la version 2, le plein écran était le réglage par défaut (jamais un choix) : on repart en fenêtré
        if settings.v < crate::model::SETTINGS_VERSION {
            settings.fullscreen = false;
            settings.v = crate::model::SETTINGS_VERSION;
        }
        Arc::new(App {
            lib: Mutex::new(lib),
            settings: Mutex::new(settings),
            scanning: AtomicBool::new(false),
            enriching: AtomicUsize::new(0),
            window: Mutex::new(None),
            update: Mutex::new(updater::initial()),
            update_checking: AtomicBool::new(false),
            update_started: AtomicBool::new(false),
        })
    }

    pub fn set_window_channel(&self, tx: Sender<WindowCmd>) {
        *self.window.lock().unwrap() = Some(tx);
    }

    pub fn window_cmd(&self, cmd: WindowCmd) {
        if let Some(tx) = self.window.lock().unwrap().as_ref() {
            let _ = tx.send(cmd);
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn set_fullscreen(&self, on: bool) {
        self.settings.lock().unwrap().fullscreen = on;
        self.save_settings();
        self.window_cmd(WindowCmd::Fullscreen(on));
    }

    pub fn set_sounds(&self, on: bool) {
        self.settings.lock().unwrap().sounds = on;
        self.save_settings();
    }

    /// Enregistre les identifiants IGDB après les avoir vérifiés ; deux champs vides les retirent.
    pub fn set_igdb(self: &Arc<Self>, client_id: &str, client_secret: &str) -> Result<(), String> {
        let keys = igdb::Keys { client_id: client_id.trim().into(), client_secret: client_secret.trim().into() };
        if keys.client_id.is_empty() && keys.client_secret.is_empty() {
            igdb::clear();
            return Ok(());
        }
        if keys.client_id.is_empty() || keys.client_secret.is_empty() {
            return Err("il faut le Client ID et le Client Secret".into());
        }
        igdb::check(&keys)?;
        igdb::save(&keys)?;
        // Les jeux restés sans résultat méritent un nouvel essai avec cette source
        for g in self.lib.lock().unwrap().games.iter_mut().filter(|g| g.meta.provider == "none") {
            g.meta.provider.clear();
        }
        self.save();
        self.enrich_missing();
        Ok(())
    }

    pub fn set_splash(&self, on: bool) {
        self.settings.lock().unwrap().splash = on;
        self.save_settings();
    }

    pub fn set_auto_update(&self, on: bool) {
        {
            let mut s = self.settings.lock().unwrap();
            s.auto_update = on;
            // Qui réactive les mises à jour les veut toutes, même celle qu'il avait écartée
            if on {
                s.skip_version.clear();
            }
        }
        self.save_settings();
    }

    pub fn set_skip_version(&self, version: &str) {
        self.settings.lock().unwrap().skip_version = version.chars().take(32).collect();
        self.save_settings();
    }

    /// Au démarrage : cherche tout de suite une mise à jour, pendant que l'animation d'ouverture joue.
    pub fn check_at_start(self: &Arc<Self>) {
        if !self.update_started.swap(true, Ordering::SeqCst) {
            self.check_updates(false);
        }
    }

    /// Cherche une mise à jour. Elle n'est téléchargée que si les mises à jour automatiques sont activées
    /// ou si l'utilisateur la demande (`manual`, qui affiche aussi les erreurs).
    pub fn check_updates(self: &Arc<Self>, manual: bool) {
        if self.update_checking.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = self.clone();
        std::thread::spawn(move || {
            let previous = app.update.lock().unwrap().clone();
            let mut info = match updater::check_remote() {
                Ok(remote) => {
                    let mut info = remote.info.clone();
                    info.ready = previous.ready && previous.latest == info.latest;
                    if info.available && info.can_self_update && !info.ready && (manual || app.settings().auto_update) {
                        // L'interface sait qu'il y a une version avant la fin du téléchargement
                        *app.update.lock().unwrap() = info.clone();
                        match updater::download(&remote) {
                            Ok(()) => info.ready = true,
                            Err(e) if manual => info.error = e,
                            Err(_) => {}
                        }
                    }
                    info
                }
                Err(e) => {
                    let mut info = previous.clone();
                    if manual {
                        info.error = e;
                    }
                    info
                }
            };
            info.checked_at = paths::now();
            *app.update.lock().unwrap() = info;
            app.update_checking.store(false, Ordering::SeqCst);
        });
    }

    pub fn update_url(&self) -> String {
        self.update.lock().unwrap().url.clone()
    }

    /// Installe tout de suite la mise à jour téléchargée et relance Orbit.
    pub fn apply_update(&self) -> bool {
        if updater::apply_pending() {
            self.window_cmd(WindowCmd::Quit);
            true
        } else {
            false
        }
    }

    fn save_settings(&self) {
        let _ = std::fs::create_dir_all(paths::data_dir());
        if let Ok(t) = serde_json::to_string_pretty(&*self.settings.lock().unwrap()) {
            let _ = std::fs::write(paths::settings_file(), t);
        }
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(paths::data_dir());
        let text = serde_json::to_string_pretty(&*self.lib.lock().unwrap());
        if let Ok(t) = text {
            // Écriture dans un fichier voisin puis renommage : jamais de bibliothèque à moitié écrite
            let tmp = paths::data_dir().join("library.json.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, paths::library_file());
            }
        }
    }

    pub fn state(&self) -> StateView {
        let games = self
            .lib
            .lock()
            .unwrap()
            .games
            .iter()
            .filter(|g| g.installed && !g.hidden)
            .map(|g| GameView { safe_id: paths::safe_id(&g.id), game: g.clone() })
            .collect();
        StateView {
            games,
            scanning: self.scanning.load(Ordering::Relaxed),
            enriching: self.enriching.load(Ordering::Relaxed),
            settings: self.settings(),
            update: self.update.lock().unwrap().clone(),
            update_checking: self.update_checking.load(Ordering::Relaxed),
            igdb: igdb::status(),
            steam_found: steam::steam_root().is_some(),
            epic_found: epic::installed(),
            ubisoft_found: stores::ubisoft_installed(),
            gog_found: stores::gog_installed(),
            ea_found: stores::ea_installed(),
            heroic_found: heroic::installed(),
            lutris_found: lutris::installed(),
        }
    }

    pub fn game(&self, id: &str) -> Option<Game> {
        self.lib.lock().unwrap().games.iter().find(|g| g.id == id).cloned()
    }

    fn with_game<R>(&self, id: &str, f: impl FnOnce(&mut Game) -> R) -> Option<R> {
        let r = self.lib.lock().unwrap().games.iter_mut().find(|g| g.id == id).map(f);
        if r.is_some() {
            self.save();
        }
        r
    }

    /// Relit Steam, Epic, Ubisoft, GOG et EA, met la bibliothèque à jour (sans rien perdre des réglages).
    pub fn scan(&self) {
        let steam_games = steam::scan();
        let epic_games = epic::scan();
        let store_games = stores::scan();
        let now = paths::now();
        {
            let mut lib = self.lib.lock().unwrap();
            for g in lib.games.iter_mut().filter(|g| g.source != "custom") {
                g.installed = false;
            }
            for s in steam_games {
                let id = format!("steam:{}", s.appid);
                let secs = s.playtime_min * 60;
                if let Some(g) = lib.games.iter_mut().find(|g| g.id == id) {
                    g.installed = true;
                    g.install_dir = s.install_dir;
                    g.play_seconds = g.play_seconds.max(secs);
                    g.last_played = g.last_played.max(s.last_played);
                } else {
                    lib.games.push(Game {
                        id,
                        title: s.name,
                        source: "steam".into(),
                        launch: Launch::Steam { appid: s.appid },
                        install_dir: s.install_dir,
                        meta: Meta::default(),
                        last_played: s.last_played,
                        play_seconds: secs,
                        favorite: false,
                        hidden: false,
                        added: now,
                        installed: true,
                    });
                }
            }
            for e in epic_games {
                let id = format!("epic:{}", e.app_name);
                if let Some(g) = lib.games.iter_mut().find(|g| g.id == id) {
                    g.installed = true;
                    g.install_dir = e.install_dir;
                    g.launch = Launch::Epic { app_name: e.app_name, uri: e.uri };
                } else {
                    lib.games.push(Game {
                        id,
                        title: e.title,
                        source: "epic".into(),
                        launch: Launch::Epic { app_name: e.app_name, uri: e.uri },
                        install_dir: e.install_dir,
                        meta: Meta::default(),
                        last_played: 0,
                        play_seconds: 0,
                        favorite: false,
                        hidden: false,
                        added: now,
                        installed: true,
                    });
                }
            }
            for s in store_games {
                if let Some(g) = lib.games.iter_mut().find(|g| g.id == s.id) {
                    g.installed = true;
                    g.install_dir = s.install_dir;
                    g.launch = s.launch;
                } else {
                    lib.games.push(Game {
                        id: s.id,
                        title: s.title,
                        source: s.source.into(),
                        launch: s.launch,
                        install_dir: s.install_dir,
                        meta: Meta::default(),
                        last_played: 0,
                        play_seconds: 0,
                        favorite: false,
                        hidden: false,
                        added: now,
                        installed: true,
                    });
                }
            }
        }
        self.save();
    }

    /// Analyse en tâche de fond, puis recherche des métadonnées manquantes.
    pub fn scan_in_background(self: &Arc<Self>) {
        if self.scanning.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = self.clone();
        std::thread::spawn(move || {
            app.scan();
            app.scanning.store(false, Ordering::SeqCst);
            app.enrich_missing();
        });
    }

    /// Cherche les métadonnées des jeux qui n'en ont pas encore.
    pub fn enrich_missing(self: &Arc<Self>) {
        let todo: Vec<String> = self
            .lib
            .lock()
            .unwrap()
            .games
            .iter()
            .filter(|g| g.installed && g.source != "custom" && (g.meta.provider.is_empty() || (g.meta.provider == "steam" && g.meta.art.v < crate::model::ART_VERSION) || needs_gog_art(g)))
            .map(|g| g.id.clone())
            .collect();
        if todo.is_empty() || self.enriching.load(Ordering::SeqCst) > 0 {
            return;
        }
        self.enriching.store(todo.len(), Ordering::SeqCst);
        let app = self.clone();
        std::thread::spawn(move || {
            for id in todo {
                if let Some(mut g) = app.game(&id) {
                    if needs_gog_art(&g) {
                        // Jeu GOG sans jaquette (reconnu à tort par titre) : on reprend la fiche officielle de GOG
                        if let Some(c) = meta::gog_candidate(g.id.strip_prefix("gog:").unwrap_or("")) {
                            meta::apply(&mut g, &c);
                        }
                    } else if !g.meta.provider.is_empty() {
                        // Déjà reconnu : on refait seulement les images (ancienne version de la recherche)
                        meta::refresh_art(&mut g);
                    } else if !meta::enrich(&mut g) {
                        // Rien trouvé : on le note pour ne pas réessayer à chaque démarrage
                        g.meta.provider = "none".into();
                    }
                    app.with_game(&id, |slot| slot.meta = g.meta.clone());
                }
                app.enriching.fetch_sub(1, Ordering::SeqCst);
            }
        });
    }

    pub fn launch(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let game = self.game(id).ok_or("jeu inconnu")?;
        let child = launch::launch(&game)?;
        let start = paths::now();
        self.with_game(id, |g| g.last_played = start);
        if let Some(mut child) = child {
            let app = self.clone();
            let id = id.to_string();
            std::thread::spawn(move || {
                let _ = child.wait();
                let secs = paths::now().saturating_sub(start);
                app.with_game(&id, |g| g.play_seconds += secs);
            });
        }
        Ok(())
    }

    pub fn toggle_favorite(&self, id: &str) {
        self.with_game(id, |g| g.favorite = !g.favorite);
    }

    pub fn edit(&self, id: &str, title: Option<String>, args: Option<String>) {
        self.with_game(id, |g| {
            if let Some(t) = title.filter(|t| !t.trim().is_empty()) {
                g.title = t.trim().to_string();
            }
            if let (Some(a), Launch::Exe { args, .. }) = (args, &mut g.launch) {
                *args = a;
            }
        });
    }

    /// Retire un jeu de la bibliothèque : les jeux ajoutés à la main disparaissent de la liste,
    /// les autres sont seulement masqués. Aucun fichier du jeu n'est touché.
    pub fn remove(&self, id: &str) {
        {
            let mut lib = self.lib.lock().unwrap();
            if let Some(pos) = lib.games.iter().position(|g| g.id == id) {
                if lib.games[pos].source == "custom" {
                    lib.games.remove(pos);
                } else {
                    lib.games[pos].hidden = true;
                }
            }
        }
        self.save();
    }

    pub fn apply(&self, id: &str, cand: &Candidate) -> Option<Game> {
        let mut g = self.game(id)?;
        meta::apply(&mut g, cand);
        self.with_game(id, |slot| slot.meta = g.meta.clone());
        self.game(id)
    }

    /// Ajoute (ou met à jour) un jeu à partir de son exécutable.
    pub fn add_custom(&self, path: &str, title: &str, args: &str, cand: Option<Candidate>) -> Result<Game, String> {
        let p = std::path::Path::new(path);
        if !p.is_file() && !crate::launch::is_app_bundle(p) {
            return Err("ce fichier n'existe pas".into());
        }
        let id = format!("custom:{:016x}", fnv(path));
        let title = if title.trim().is_empty() { meta::guess_title(path) } else { title.trim().to_string() };
        {
            let mut lib = self.lib.lock().unwrap();
            let workdir = std::path::Path::new(path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let launch = Launch::Exe { path: path.into(), args: args.into(), workdir: workdir.clone() };
            if let Some(g) = lib.games.iter_mut().find(|g| g.id == id) {
                g.title = title;
                g.launch = launch;
            } else {
                lib.games.push(Game {
                    id: id.clone(),
                    title,
                    source: "custom".into(),
                    launch,
                    install_dir: workdir,
                    meta: Meta::default(),
                    last_played: 0,
                    play_seconds: 0,
                    favorite: false,
                    hidden: false,
                    added: paths::now(),
                    installed: true,
                });
            }
        }
        self.save();
        match cand {
            Some(c) => self.apply(&id, &c),
            None => self.game(&id),
        }
        .ok_or_else(|| "ajout impossible".to_string())
    }
}

#[cfg(test)]
mod tests_donnees {
    #[test]
    fn un_fichier_illisible_est_garde_de_cote() {
        let dir = std::env::temp_dir().join(format!("orbit-donnees-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library.json");
        std::fs::write(&file, "{ abîmé").unwrap();
        let v: Vec<u32> = super::read_or_keep(&file);
        assert!(v.is_empty());
        let kept: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().contains("library.json.illisible-"))
            .collect();
        assert_eq!(std::fs::read_to_string(&kept[0]).unwrap(), "{ abîmé");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
