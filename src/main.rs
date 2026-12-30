// Pas de console derrière la fenêtre
#![cfg_attr(windows, windows_subsystem = "windows")]

use orbit::app::{App, WindowCmd};
use tauri::{WebviewUrl, WebviewWindowBuilder};

fn main() {
    // Une mise à jour téléchargée s'installe ici, avant d'ouvrir la fenêtre
    let updated = orbit::updater::cleanup_old();
    if orbit::updater::apply_pending() {
        return;
    }
    let app = App::new();
    tauri::Builder::default()
        .setup(move |tauri_app| {
            let (tx, rx) = std::sync::mpsc::channel();
            app.set_window_channel(tx);
            // La fenêtre affiche la même interface que le mode navigateur, sur un port libre
            let address = orbit::server::start(app.clone(), 0)?;
            let allowed = format!("{address}/");
            let builder = WebviewWindowBuilder::new(tauri_app, "main", WebviewUrl::External(address.parse()?))
                .title("Orbit")
                .inner_size(1280.0, 720.0)
                .center()
                .min_inner_size(960.0, 540.0)
                .fullscreen(app.settings().fullscreen)
                // Laisse le glisser-déposer à la page
                .disable_drag_drop_handler()
                // La fenêtre reste sur le launcher
                .on_navigation(move |url| url.as_str().starts_with(&allowed));
            // Les sons de l'interface doivent pouvoir jouer dès qu'on touche à la manette (sans clic ni touche d'abord)
            #[cfg(windows)]
            let builder = builder.additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required");
            let window = builder.build()?;
            // Après une mise à jour, l'ancienne fenêtre s'est fermée et Windows laisse la nouvelle derrière
            // les autres : on la ramène devant
            if updated {
                let _ = window.set_focus();
            }
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || {
                for cmd in rx {
                    match cmd {
                        WindowCmd::Fullscreen(on) => {
                            let _ = window.set_fullscreen(on);
                        }
                        WindowCmd::Quit => handle.exit(0),
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("impossible d'ouvrir la fenêtre");
}
