//! Orbit en ligne de commande : sert à tester sans fenêtre.
//!   orbit-cli serve [port]     interface dans un navigateur (http://127.0.0.1:port)
//!   orbit-cli scan             liste les jeux installés (Steam, Epic, Ubisoft, GOG)
//!   orbit-cli search <titre>   cherche des métadonnées
//!   orbit-cli guess <exe>      devine le titre d'un exécutable

use orbit::{app::App, epic, meta, steam, stores};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("serve") => {
            let port: u16 = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(7878);
            let app = App::new();
            match orbit::server::start(app, port) {
                Ok(addr) => {
                    println!("Orbit : {addr}  (Ctrl+C pour arrêter)");
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(3600));
                    }
                }
                Err(e) => eprintln!("Impossible de démarrer : {e}"),
            }
        }
        Some("update") => match orbit::updater::check_remote() {
            Ok(r) => {
                let i = r.info.clone();
                println!("Version actuelle : {}", i.current);
                println!("Dernière version : {}{}", i.latest, if i.available { "  (mise à jour disponible)" } else { "" });
                println!("Remplacement automatique ici : {}", if i.can_self_update { "oui" } else { "non (page de téléchargement)" });
                if args.get(1).map(|s| s.as_str()) == Some("--download") && i.available && i.can_self_update {
                    match orbit::updater::download(&r) {
                        Ok(()) => println!("Téléchargée : s'installera au prochain lancement."),
                        Err(e) => eprintln!("Échec : {e}"),
                    }
                }
            }
            Err(e) => eprintln!("Vérification impossible : {e}"),
        },
        Some("scan") => {
            println!("Steam : {}", steam::steam_root().map(|p| p.display().to_string()).unwrap_or("introuvable".into()));
            for g in steam::scan() {
                println!("  [steam {}] {}  ({} min)", g.appid, g.name, g.playtime_min);
            }
            let epic = epic::scan();
            println!("Epic : {} jeu(x)", epic.len());
            for g in epic {
                println!("  [epic {}] {}", g.app_name, g.title);
            }
            let others = stores::scan();
            let yn = |b: bool| if b { "installé" } else { "absent" };
            println!("Ubisoft Connect : {} · GOG Galaxy : {} · app EA : {}", yn(stores::ubisoft_installed()), yn(stores::gog_installed()), yn(stores::ea_installed()));
            println!("Heroic : {} · Lutris : {}", yn(orbit::heroic::installed()), yn(orbit::lutris::installed()));
            for g in others {
                println!("  [{}] {}  ({})", g.source, g.title, g.install_dir);
            }
        }
        Some("search") => {
            let title = args[1..].join(" ");
            for c in meta::search(&title) {
                println!(
                    "{:>3.0} %  [{}] {} ({}) – {} – {}",
                    c.score * 100.0,
                    c.provider,
                    c.title,
                    c.year.map(|y| y.to_string()).unwrap_or("?".into()),
                    c.developer,
                    c.genres.join(", ")
                );
            }
        }
        Some("guess") => println!("{}", meta::guess_title(&args[1..].join(" "))),
        _ => println!("Usage : orbit-cli serve [port] | scan | search <titre> | guess <exe>"),
    }
}
