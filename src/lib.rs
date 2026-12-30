//! Moteur d'Orbit : lecture de Steam et Epic, jeux perso, métadonnées, lancement et API locale.
//! Utilisé par la fenêtre (main.rs) et par la ligne de commande (bin/orbit-cli.rs).

pub mod app;
pub mod battery;
pub mod epic;
pub mod heroic;
pub mod igdb;
pub mod launch;
pub mod lutris;
pub mod meta;
pub mod model;
pub mod paths;
pub mod server;
pub mod steam;
pub mod stores;
pub mod updater;
pub mod vdf;
