//! IGDB (facultatif) : une source en plus, avec les identifiants Twitch de l'utilisateur.
//! Sans identifiants, rien n'est envoyé. Ils restent dans `igdb.json`, à côté de la bibliothèque,
//! et ne partent que vers Twitch (pour le jeton) et IGDB (pour les recherches).

use crate::model::Candidate;
use crate::{meta, paths};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Mutex;
use std::time::Duration;

const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
const GAMES_URL: &str = "https://api.igdb.com/v4/games";
const IMAGES: &str = "https://images.igdb.com/igdb/image/upload";

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Keys {
    pub client_id: String,
    pub client_secret: String,
}

/// Ce que l'interface a le droit de savoir : jamais le secret.
#[derive(Serialize, Clone, Default)]
pub struct Status {
    pub configured: bool,
    pub client_id: String,
}

/// Jeton en cours : (identifiants qui l'ont obtenu, jeton, expiration en secondes Unix).
static TOKEN: Mutex<Option<(String, String, u64)>> = Mutex::new(None);

fn keys_file() -> std::path::PathBuf {
    paths::data_dir().join("igdb.json")
}

pub fn load() -> Option<Keys> {
    let k: Keys = serde_json::from_str(&std::fs::read_to_string(keys_file()).ok()?).ok()?;
    (!k.client_id.is_empty() && !k.client_secret.is_empty()).then_some(k)
}

pub fn status() -> Status {
    load().map_or_else(Status::default, |k| Status { configured: true, client_id: k.client_id })
}

pub fn save(keys: &Keys) -> Result<(), String> {
    let text = serde_json::to_string_pretty(keys).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(paths::data_dir()).map_err(|e| e.to_string())?;
    std::fs::write(keys_file(), text).map_err(|e| format!("impossible d'enregistrer : {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(keys_file(), std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn clear() {
    let _ = std::fs::remove_file(keys_file());
    *TOKEN.lock().unwrap() = None;
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into()
}

/// Demande un jeton à Twitch : sert aussi à vérifier les identifiants.
fn fetch_token(url: &str, keys: &Keys) -> Result<(String, u64), String> {
    let form = [("client_id", keys.client_id.as_str()), ("client_secret", keys.client_secret.as_str()), ("grant_type", "client_credentials")];
    let mut resp = agent().post(url).send_form(form).map_err(|e| match e {
        ureq::Error::StatusCode(400 | 401 | 403) => "Twitch refuse ces identifiants".to_string(),
        e => format!("Twitch injoignable : {e}"),
    })?;
    let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let token = v["access_token"].as_str().ok_or("réponse inattendue de Twitch")?;
    Ok((token.to_string(), v["expires_in"].as_u64().unwrap_or(3600)))
}

fn token(keys: &Keys) -> Result<String, String> {
    let owner = format!("{}:{}", keys.client_id, keys.client_secret);
    let mut cached = TOKEN.lock().unwrap();
    if let Some((o, t, end)) = cached.as_ref() {
        if *o == owner && paths::now() < *end {
            return Ok(t.clone());
        }
    }
    let (t, secs) = fetch_token(TOKEN_URL, keys)?;
    *cached = Some((owner, t.clone(), paths::now() + secs.saturating_sub(60)));
    Ok(t)
}

/// Vérifie les identifiants auprès de Twitch.
pub fn check(keys: &Keys) -> Result<(), String> {
    token(keys).map(|_| ())
}

/// Cherche un jeu ; liste vide sans identifiants ou si le service ne répond pas.
pub fn search(title: &str) -> Vec<Candidate> {
    let Some(keys) = load() else { return Vec::new() };
    let Ok(token) = token(&keys) else { return Vec::new() };
    match query(GAMES_URL, &keys, &token, title) {
        Ok(list) => list,
        Err(expired) => {
            if expired {
                *TOKEN.lock().unwrap() = None;
            }
            Vec::new()
        }
    }
}

/// Erreur : vrai quand le jeton n'est plus accepté.
fn query(url: &str, keys: &Keys, token: &str, title: &str) -> Result<Vec<Candidate>, bool> {
    let wanted = title.replace(['"', '\\'], " ");
    let body = format!(
        "search \"{wanted}\"; fields name,summary,first_release_date,cover.image_id,artworks.image_id,screenshots.image_id,genres.name,involved_companies.developer,involved_companies.company.name; limit 10;"
    );
    let mut resp = agent()
        .post(url)
        .header("Client-ID", &keys.client_id)
        .header("Authorization", &format!("Bearer {token}"))
        .send(body)
        .map_err(|e| matches!(e, ureq::Error::StatusCode(401)))?;
    let text = resp.body_mut().read_to_string().map_err(|_| false)?;
    let v: Value = serde_json::from_str(&text).map_err(|_| false)?;
    Ok(v.as_array().map(|a| a.iter().filter_map(|g| candidate(g, title)).collect()).unwrap_or_default())
}

fn candidate(g: &Value, wanted: &str) -> Option<Candidate> {
    let name = g["name"].as_str()?;
    let image = |v: &Value, size: &str| v["image_id"].as_str().map(|id| format!("{IMAGES}/t_{size}/{id}.jpg"));
    let developer = g["involved_companies"]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["developer"].as_bool() == Some(true)))
        .and_then(|c| c["company"]["name"].as_str());
    Some(Candidate {
        provider: "igdb".into(),
        id: g["id"].as_u64()?.to_string(),
        title: name.to_string(),
        year: g["first_release_date"].as_i64().map(year_of),
        developer: developer.unwrap_or_default().to_string(),
        genres: g["genres"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).map(french_genre).collect()).unwrap_or_default(),
        description: g["summary"].as_str().unwrap_or("").to_string(),
        score: meta::similarity(wanted, name),
        header_image: image(&g["cover"], "cover_big_2x").unwrap_or_default(),
        hero_image: image(&g["artworks"][0], "1080p").or_else(|| image(&g["screenshots"][0], "1080p")).unwrap_or_default(),
    })
}

fn french_genre(name: &str) -> String {
    match name {
        "Adventure" => "Aventure",
        "Fighting" => "Combat",
        "Shooter" => "Tir",
        "Music" => "Musique",
        "Platform" => "Plateforme",
        "Puzzle" => "Réflexion",
        "Racing" => "Course",
        "Real Time Strategy (RTS)" => "Stratégie en temps réel",
        "Role-playing (RPG)" => "Jeu de rôle",
        "Simulator" => "Simulation",
        "Sport" => "Sport",
        "Strategy" => "Stratégie",
        "Turn-based strategy (TBS)" => "Stratégie au tour par tour",
        "Tactical" => "Tactique",
        "Indie" => "Indépendant",
        "Card & Board Game" => "Cartes et plateau",
        "Pinball" => "Flipper",
        other => other,
    }
    .to_string()
}

/// Année d'une date Unix (calendrier grégorien).
fn year_of(ts: i64) -> u32 {
    let z = ts.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let month_from_march = (5 * doy + 2) / 153;
    (yoe + era * 400 + i64::from(month_from_march >= 10)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annee_d_une_date_unix() {
        assert_eq!(year_of(0), 1970);
        assert_eq!(year_of(1_572_480_000), 2019); // 31/10/2019
        assert_eq!(year_of(1_577_836_799), 2019); // dernière seconde de 2019
        assert_eq!(year_of(1_577_836_800), 2020);
    }

    #[test]
    fn jeton_puis_recherche_sur_un_faux_serveur() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.server_addr());
        let fake = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for reply in [
                r#"{"access_token":"jeton","expires_in":5000,"token_type":"bearer"}"#,
                r#"[{"id":7,"name":"Luigi's Mansion 3","first_release_date":1572480000,"summary":"A hotel.","cover":{"image_id":"co1"},"screenshots":[{"image_id":"sc1"}],"genres":[{"name":"Adventure"}],"involved_companies":[{"developer":false,"company":{"name":"Editeur"}},{"developer":true,"company":{"name":"Studio"}}]}]"#,
            ] {
                let mut req = server.recv().unwrap();
                let mut body = String::new();
                req.as_reader().read_to_string(&mut body).unwrap();
                let auth = req.headers().iter().find(|h| h.field.equiv("Authorization")).map(|h| h.value.to_string());
                seen.push((req.url().to_string(), body, auth));
                req.respond(tiny_http::Response::from_string(reply)).unwrap();
            }
            seen
        });
        let keys = Keys { client_id: "moi".into(), client_secret: "s&cret".into() };
        let (token, _) = fetch_token(&format!("{base}/token"), &keys).unwrap();
        let list = query(&format!("{base}/games"), &keys, &token, "Luigi's \"Mansion\" 3").unwrap();
        let seen = fake.join().unwrap();

        // Le secret part dans le corps du formulaire, pas dans l'adresse
        assert_eq!(seen[0].0, "/token");
        assert!(seen[0].1.contains("client_secret=s%26cret"));
        assert_eq!(seen[1].2.as_deref(), Some("Bearer jeton"));
        assert!(seen[1].1.starts_with("search \"Luigi's  Mansion  3\";"));
        let c = &list[0];
        assert_eq!((c.year, c.developer.as_str(), c.genres[0].as_str()), (Some(2019), "Studio", "Aventure"));
        assert!(c.header_image.ends_with("/t_cover_big_2x/co1.jpg"));
        assert!(c.hero_image.ends_with("/t_1080p/sc1.jpg"));
    }
}
