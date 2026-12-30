//! Données de la bibliothèque.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Art {
    #[serde(default)]
    pub cover: bool,
    #[serde(default)]
    pub hero: bool,
    #[serde(default)]
    pub logo: bool,
    /// La jaquette est bien verticale (sinon l'interface compose bannière + logo)
    #[serde(default)]
    pub cover_portrait: bool,
    /// Version de la recherche d'images : permet de refaire celles des anciennes bibliothèques
    #[serde(default)]
    pub v: u8,
    /// Date de téléchargement, pour que l'interface recharge les images modifiées
    #[serde(default)]
    pub rev: u64,
}

/// Version actuelle de la recherche d'images.
pub const ART_VERSION: u8 = 2;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Meta {
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub developer: String,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub description: String,
    /// D'où viennent les informations ("steam", "manuel"…), vide si rien trouvé.
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub provider_id: String,
    /// Confiance de la détection, de 0 à 1.
    #[serde(default)]
    pub confidence: f32,
    #[serde(default)]
    pub art: Art,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind")]
pub enum Launch {
    Steam { appid: u64 },
    Epic { app_name: String, uri: String },
    /// Lien ouvert par le lanceur du jeu (ex. uplay://launch/…)
    Uri { uri: String },
    Exe { path: String, args: String, workdir: String },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Game {
    pub id: String,
    pub title: String,
    /// "steam", "epic", "ubisoft", "gog" ou "custom"
    pub source: String,
    pub launch: Launch,
    #[serde(default)]
    pub install_dir: String,
    #[serde(default)]
    pub meta: Meta,
    #[serde(default)]
    pub last_played: u64,
    #[serde(default)]
    pub play_seconds: u64,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub added: u64,
    /// Faux quand le jeu Steam/Epic a disparu du disque (on garde ses réglages au cas où il revienne).
    #[serde(default = "yes")]
    pub installed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Library {
    #[serde(default)]
    pub games: Vec<Game>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    /// Plein écran (faux par défaut : Orbit s'ouvre dans une fenêtre)
    #[serde(default)]
    pub fullscreen: bool,
    /// Version du format des réglages (sert à migrer les anciens fichiers)
    #[serde(default)]
    pub v: u8,
    /// Vrai : la mise à jour trouvée à l'ouverture s'installe seule. Faux : Orbit demande.
    #[serde(default = "yes")]
    pub auto_update: bool,
    /// Petits sons dans l'interface
    #[serde(default = "yes")]
    pub sounds: bool,
    /// Animation du logo à l'ouverture
    #[serde(default = "yes")]
    pub splash: bool,
    /// Version pour laquelle l'utilisateur a choisi « ne plus demander »
    #[serde(default)]
    pub skip_version: String,
}

/// 1 : plein écran par défaut ; 2 : fenêtré par défaut.
pub const SETTINGS_VERSION: u8 = 2;

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings { fullscreen: false, v: SETTINGS_VERSION, auto_update: true, sounds: true, splash: true, skip_version: String::new() }
    }
}

/// Un résultat de recherche de métadonnées.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Candidate {
    pub provider: String,
    pub id: String,
    pub title: String,
    pub year: Option<u32>,
    pub developer: String,
    pub genres: Vec<String>,
    pub description: String,
    /// Ressemblance avec le titre cherché, de 0 à 1.
    pub score: f32,
    /// Images distantes à télécharger en repli si le cache de Steam ne les a pas.
    #[serde(default)]
    pub header_image: String,
    /// Grande image de fond (bannière), quand la source en donne une.
    #[serde(default)]
    pub hero_image: String,
}
