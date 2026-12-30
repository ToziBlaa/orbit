//! Détection des métadonnées par titre. Par défaut, uniquement des sources ouvertes (aucune clé, aucun compte) :
//! - le magasin Steam (recherche + fiche, jaquettes sur le CDN de Steam) ;
//! - le catalogue GOG, puis Lutris (jaquettes et année), puis Wikipédia + Wikidata pour ce qui n'est pas sur Steam ;
//! - IGDB en plus, seulement si l'utilisateur a saisi ses identifiants (voir `igdb.rs`).

use crate::model::{Art, Candidate, Game, Launch, Meta, ART_VERSION};
use crate::{igdb, paths, steam};
use serde_json::Value;
use std::time::Duration;

const UA: &str = "OrbitLauncher/0.1 (launcher local)";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(UA)
        .build()
        .into()
}

fn get_json(url: &str) -> Option<Value> {
    let text = agent().get(url).call().ok()?.body_mut().read_to_string().ok()?;
    serde_json::from_str(&text).ok()
}

fn get_bytes(url: &str) -> Option<Vec<u8>> {
    let bytes = agent().get(url).call().ok()?.body_mut().read_to_vec().ok()?;
    // Une page d'erreur n'est pas une image
    (bytes.len() > 500).then_some(bytes)
}

/// Encode un texte pour une adresse web.
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

// ---------------------------------------------------------------- titres

fn normalize(s: &str) -> String {
    let mut out = String::new();
    let mut sep = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            sep = false;
        } else if !sep {
            out.push(' ');
            sep = true;
        }
    }
    out.trim().to_string()
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// "Grand Theft Auto VI" et "Grand Theft Auto 6" désignent le même jeu.
fn arabic_numbers(title: &str) -> String {
    const ROMAN: [&str; 14] = ["ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv", "xv"];
    let words: Vec<String> = title
        .split(' ')
        .map(|w| ROMAN.iter().position(|r| *r == w).map_or_else(|| w.to_string(), |i| (i + 2).to_string()))
        .collect();
    words.join(" ")
}

/// Développe un sigle courant en début de titre ("GTA6" -> "Grand Theft Auto 6"). `None` s'il n'y en a pas.
pub fn expand_title(title: &str) -> Option<String> {
    const SIGLES: [(&str, &str); 8] = [
        ("gta", "Grand Theft Auto"),
        ("rdr", "Red Dead Redemption"),
        ("cod", "Call of Duty"),
        ("nfs", "Need for Speed"),
        ("tlou", "The Last of Us"),
        ("mgs", "Metal Gear Solid"),
        ("ff", "Final Fantasy"),
        ("csgo", "Counter-Strike Global Offensive"),
    ];
    let n = normalize(title);
    let (first, rest) = n.split_once(' ').unwrap_or((&n, ""));
    // Le numéro est souvent collé au sigle : "gta6", "rdr2"
    let letters = first.trim_end_matches(|c: char| c.is_ascii_digit());
    let full = SIGLES.iter().find(|(s, _)| *s == letters)?.1;
    Some([full, &first[letters.len()..], rest].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" "))
}

/// Ressemblance entre deux titres, de 0 à 1.
pub fn similarity(a: &str, b: &str) -> f32 {
    let (a, b) = (arabic_numbers(&normalize(a)), arabic_numbers(&normalize(b)));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let (ca, cb): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let ratio = 1.0 - levenshtein(&ca, &cb) as f32 / ca.len().max(cb.len()) as f32;
    let wa: std::collections::HashSet<&str> = a.split(' ').collect();
    let wb: std::collections::HashSet<&str> = b.split(' ').collect();
    let inter = wa.intersection(&wb).count() as f32;
    let union = wa.union(&wb).count() as f32;
    (ratio * 0.65 + (inter / union) * 0.35).clamp(0.0, 0.99)
}

/// Titre probable d'un jeu d'après son exécutable et son dossier.
pub fn guess_title(exe: &str) -> String {
    let p = std::path::Path::new(exe);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let generic = |s: &str| {
        let n = normalize(s);
        n.len() < 3
            || ["game", "launcher", "start", "run", "main", "app", "client", "play", "launch", "bin", "binaries", "win64", "x64", "release"]
                .iter()
                .any(|g| n == *g)
    };
    let mut name = stem.clone();
    if generic(&name) {
        // On remonte les dossiers jusqu'à un nom parlant
        let mut dir = p.parent();
        while let Some(d) = dir {
            let n = d.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if !n.is_empty() && !generic(n) {
                name = n.to_string();
                break;
            }
            dir = d.parent();
        }
    }
    let cleaned = clean_title(&name);
    // Si le nettoyage ne laisse rien (ex. "Setup.exe"), on garde le nom brut plutôt qu'un titre vide
    if cleaned.is_empty() {
        name
    } else {
        cleaned
    }
}

pub fn clean_title(raw: &str) -> String {
    // "HollowKnight_portable" -> "Hollow Knight"
    // On sépare les mots collés par une majuscule ("HollowKnight"), mais pas les sigles ("BeamNG")
    let chars: Vec<char> = raw.chars().collect();
    let mut spaced = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if i > 0 && chars[i - 1].is_lowercase() && c.is_uppercase() && chars.get(i + 1).map_or(false, |n| n.is_lowercase()) {
            spaced.push(' ');
        }
        spaced.push(if matches!(c, '_' | '.' | '-') { ' ' } else { c });
    }
    let noise = ["portable", "setup", "x64", "x86", "win64", "win32", "shipping", "launcher", "repack", "gog", "steam", "epic"];
    // Retire le bruit, et les numéros de version ("v1.2.3" devient "v1 2 3" une fois les points remplacés)
    let mut in_version = false;
    let mut words: Vec<&str> = Vec::new();
    for w in spaced.split_whitespace() {
        let l = w.to_lowercase();
        let starts_version = l.starts_with('v') && l[1..].chars().next().map_or(false, |c| c.is_ascii_digit());
        if starts_version {
            in_version = true;
            continue;
        }
        if in_version && l.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        in_version = false;
        if !noise.contains(&l.as_str()) {
            words.push(w);
        }
    }
    let mut t = words.join(" ");
    // Retire ce qui est entre parenthèses ou crochets
    while let (Some(a), Some(b)) = (t.find(|c| c == '(' || c == '['), t.find(|c| c == ')' || c == ']')) {
        if b > a {
            t.replace_range(a..=b, "");
        } else {
            break;
        }
    }
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn year_in(s: &str) -> Option<u32> {
    let b: Vec<char> = s.chars().collect();
    for i in 0..b.len().saturating_sub(3) {
        let w: String = b[i..i + 4].iter().collect();
        if w.chars().all(|c| c.is_ascii_digit()) {
            let y: u32 = w.parse().ok()?;
            if (1970..=2100).contains(&y) {
                return Some(y);
            }
        }
    }
    None
}

// ---------------------------------------------------------------- Steam

fn steam_details(appid: u64) -> Option<Candidate> {
    let v = get_json(&format!("https://store.steampowered.com/api/appdetails?appids={appid}&l=french&cc=FR"))?;
    let d = v.get(appid.to_string())?;
    if !d.get("success")?.as_bool()? {
        return None;
    }
    let data = d.get("data")?;
    if data.get("type").and_then(|t| t.as_str()) != Some("game") {
        return None;
    }
    let list = |k: &str, f: &str| -> Vec<String> {
        data.get(k)
            .and_then(|a| a.as_array())
            .map(|a| a.iter().filter_map(|x| if f.is_empty() { x.as_str() } else { x.get(f)?.as_str() }).map(String::from).collect())
            .unwrap_or_default()
    };
    Some(Candidate {
        provider: "steam".into(),
        id: appid.to_string(),
        title: data.get("name")?.as_str()?.to_string(),
        year: data.get("release_date").and_then(|r| r.get("date")).and_then(|d| d.as_str()).and_then(year_in),
        developer: list("developers", "").first().cloned().unwrap_or_default(),
        genres: list("genres", "description"),
        description: data.get("short_description").and_then(|s| s.as_str()).unwrap_or("").to_string(),
        score: 0.0,
        header_image: data.get("header_image").and_then(|s| s.as_str()).unwrap_or("").to_string(),
        ..Default::default()
    })
}

// ---------------------------------------------------------------- GOG

/// Retire les balises d'un texte HTML et le coupe proprement à `max` caractères.
fn plain_text(html: &str, max: usize) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'");
    let text = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= max {
        return text;
    }
    let cut: String = text.chars().take(max).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a).trim_end_matches([',', ';', ':', '.']).to_string();
    format!("{cut}…")
}

/// Fiche GOG d'après la réponse de l'API publique (`/v2/games/<numéro>`), sans clé ni compte.
pub fn gog_candidate_from(v: &Value, product_id: &str) -> Option<Candidate> {
    let embedded = v.get("_embedded")?;
    let title = embedded.get("product")?.get("title")?.as_str()?.to_string();
    let link = |k: &str| v.get("_links").and_then(|l| l.get(k)).and_then(|l| l.get("href")).and_then(|h| h.as_str()).unwrap_or("").to_string();
    let names = |k: &str| -> Vec<String> {
        embedded.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.get("name")?.as_str()).map(String::from).collect()).unwrap_or_default()
    };
    Some(Candidate {
        provider: "gog".into(),
        id: product_id.to_string(),
        title,
        year: embedded.get("product").and_then(|p| p.get("globalReleaseDate")).and_then(|d| d.as_str()).and_then(year_in),
        developer: names("developers").first().cloned().unwrap_or_default(),
        genres: names("tags").into_iter().take(3).collect(),
        description: plain_text(v.get("description").and_then(|d| d.as_str()).unwrap_or(""), 420),
        score: 1.0,
        header_image: link("boxArtImage"),
        hero_image: {
            let g = link("galaxyBackgroundImage");
            if g.is_empty() { link("backgroundImage") } else { g }
        },
    })
}

/// Un résultat du catalogue GOG (recherche par titre), d'après la réponse de l'API publique.
pub fn gog_search_from(v: &Value, title: &str) -> Vec<Candidate> {
    let Some(list) = v.get("products").and_then(|p| p.as_array()) else { return Vec::new() };
    let s = |p: &Value, k: &str| p.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    list.iter()
        .filter(|p| p.get("productType").and_then(|t| t.as_str()) == Some("game"))
        .filter_map(|p| {
            let shown = s(p, "title");
            let id = s(p, "id");
            if shown.is_empty() || id.is_empty() {
                return None;
            }
            Some(Candidate {
                provider: "gog".into(),
                id,
                score: similarity(title, &clean_title(&shown)),
                title: shown,
                year: year_in(&s(p, "releaseDate")),
                developer: p.get("developers").and_then(|d| d.as_array()).and_then(|d| d.first()).and_then(|d| d.as_str()).unwrap_or("").to_string(),
                genres: p.get("genres").and_then(|g| g.as_array()).map(|g| g.iter().filter_map(|x| x.get("name")?.as_str()).map(String::from).take(3).collect()).unwrap_or_default(),
                description: String::new(),
                header_image: s(p, "coverVertical"),
                hero_image: s(p, "galaxyBackgroundImage"),
            })
        })
        .take(5)
        .collect()
}

/// Recherche par titre dans le catalogue de GOG (API publique, sans clé ni compte).
fn gog_search(title: &str) -> Vec<Candidate> {
    let url = format!(
        "https://catalog.gog.com/v1/catalog?limit=5&query=like%3A{}&productType=in%3Agame&locale=fr-FR&countryCode=FR&currencyCode=EUR",
        url_encode(title)
    );
    get_json(&url).map(|v| gog_search_from(&v, title)).unwrap_or_default()
}

/// Fiche GOG d'un jeu dont on connaît le numéro de produit.
pub fn gog_candidate(product_id: &str) -> Option<Candidate> {
    if product_id.is_empty() || !product_id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let v = get_json(&format!("https://api.gog.com/v2/games/{product_id}?locale=fr-FR"))?;
    gog_candidate_from(&v, product_id)
}

fn steam_search(title: &str) -> Vec<Candidate> {
    let url = format!("https://store.steampowered.com/api/storesearch/?term={}&l=french&cc=FR", url_encode(title));
    let Some(v) = get_json(&url) else { return Vec::new() };
    let ids: Vec<u64> = v
        .get("items")
        .and_then(|i| i.as_array())
        .map(|a| a.iter().filter_map(|x| x.get("id")?.as_u64()).take(5).collect())
        .unwrap_or_default();
    let mut out: Vec<Candidate> = std::thread::scope(|s| {
        let hs: Vec<_> = ids.iter().map(|&id| s.spawn(move || steam_details(id))).collect();
        hs.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
    });
    for c in &mut out {
        c.score = similarity(title, &c.title);
    }
    out
}

// ---------------------------------------------------------------- Wikipédia / Wikidata

fn wikidata_ids(claims: &Value, prop: &str) -> Vec<String> {
    claims
        .get(prop)
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|c| c.pointer("/mainsnak/datavalue/value/id")?.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn wiki_search(title: &str) -> Vec<Candidate> {
    let q = format!("{title} video game");
    let url = format!(
        "https://en.wikipedia.org/w/api.php?action=query&format=json&generator=search&gsrsearch={}&gsrlimit=4\
         &prop=extracts|pageimages|pageprops&exintro=1&explaintext=1&exsentences=3&piprop=thumbnail&pithumbsize=600&pilicense=any&ppprop=wikibase_item",
        url_encode(&q)
    );
    let Some(v) = get_json(&url) else { return Vec::new() };
    let Some(pages) = v.pointer("/query/pages").and_then(|p| p.as_object()) else { return Vec::new() };
    let mut pages: Vec<&Value> = pages.values().collect();
    pages.sort_by_key(|p| p.get("index").and_then(|i| i.as_u64()).unwrap_or(99));

    let qids: Vec<String> = pages
        .iter()
        .filter_map(|p| p.pointer("/pageprops/wikibase_item")?.as_str().map(String::from))
        .collect();
    if qids.is_empty() {
        return Vec::new();
    }
    let ents = get_json(&format!(
        "https://www.wikidata.org/w/api.php?action=wbgetentities&format=json&props=claims&ids={}",
        qids.join("|")
    ));
    let entity = |q: &str| ents.as_ref().and_then(|e| e.pointer(&format!("/entities/{q}/claims")));

    // Libellés des genres et développeurs
    let mut label_ids: Vec<String> = Vec::new();
    for q in &qids {
        if let Some(c) = entity(q) {
            label_ids.extend(wikidata_ids(c, "P136").into_iter().take(3));
            label_ids.extend(wikidata_ids(c, "P178").into_iter().take(1));
        }
    }
    label_ids.sort();
    label_ids.dedup();
    let labels = if label_ids.is_empty() {
        None
    } else {
        get_json(&format!(
            "https://www.wikidata.org/w/api.php?action=wbgetentities&format=json&props=labels&languages=fr|en|mul&ids={}",
            label_ids.join("|")
        ))
    };
    let label = |id: &str| -> Option<String> {
        let l = labels.as_ref()?.pointer(&format!("/entities/{id}/labels"))?;
        l.pointer("/fr/value").or_else(|| l.pointer("/en/value")).or_else(|| l.pointer("/mul/value"))?.as_str().map(String::from)
    };

    let mut out = Vec::new();
    for p in pages {
        let Some(q) = p.pointer("/pageprops/wikibase_item").and_then(|x| x.as_str()) else { continue };
        let Some(claims) = entity(q) else { continue };
        // Un jeu vidéo a au moins un genre ou un développeur ; sinon c'est une autre page
        let genres: Vec<String> = wikidata_ids(claims, "P136").iter().take(3).filter_map(|g| label(g)).collect();
        let developer = wikidata_ids(claims, "P178").first().and_then(|d| label(d)).unwrap_or_default();
        if genres.is_empty() && developer.is_empty() {
            continue;
        }
        // Une date "dépréciée" est une ancienne annonce (jeu repoussé) : on l'ignore
        let year = claims
            .get("P577")
            .and_then(|a| a.as_array())
            .and_then(|a| a.iter().find(|c| c["rank"] != "deprecated"))
            .and_then(|c| c.pointer("/mainsnak/datavalue/value/time")?.as_str().map(String::from))
            .and_then(|t| year_in(&t));
        let page_title = p.get("title").and_then(|t| t.as_str()).unwrap_or("");
        let shown = page_title.split(" (").next().unwrap_or(page_title).to_string();
        out.push(Candidate {
            provider: "wikipedia".into(),
            id: q.to_string(),
            score: similarity(title, &shown),
            title: shown,
            year,
            developer,
            genres,
            description: p.get("extract").and_then(|e| e.as_str()).unwrap_or("").to_string(),
            header_image: p.pointer("/thumbnail/source").and_then(|s| s.as_str()).unwrap_or("").to_string(),
            ..Default::default()
        });
    }
    out
}

// ---------------------------------------------------------------- Lutris

/// Le site du lanceur Lutris : jaquettes (venues d'IGDB) et année, sans compte ni clé. Pas de résumé :
/// il est repris de Wikipédia au moment d'appliquer la fiche.
fn lutris_search(title: &str) -> Vec<Candidate> {
    get_json(&format!("https://lutris.net/api/games?search={}", url_encode(title))).map(|v| lutris_candidates(&v, title)).unwrap_or_default()
}

fn lutris_candidates(v: &Value, title: &str) -> Vec<Candidate> {
    let mut all: Vec<Candidate> = v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let name = g["name"].as_str()?;
            // Sans jaquette, Lutris n'apporte rien de plus que les autres sources
            let cover = g["coverart"].as_str().filter(|u| u.starts_with("https://"))?;
            Some(Candidate {
                provider: "lutris".into(),
                id: g["slug"].as_str()?.to_string(),
                title: name.to_string(),
                year: g["year"].as_u64().map(|y| y as u32),
                score: similarity(title, name),
                header_image: cover.to_string(),
                ..Default::default()
            })
        })
        .collect();
    all.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    all.truncate(4);
    all
}

// ---------------------------------------------------------------- API publique

/// Cherche un jeu par titre. Steam d'abord ; Wikipédia si Steam ne trouve pas de correspondance sûre.
pub fn search(title: &str) -> Vec<Candidate> {
    if normalize(title).len() < 2 {
        return Vec::new();
    }
    let expanded = expand_title(title);
    let title = expanded.as_deref().unwrap_or(title);
    let mut all = steam_search(title);
    let best_of = |l: &[Candidate]| l.iter().map(|c| c.score).fold(0.0_f32, f32::max);
    // Steam d'abord, puis IGDB (s'il est configuré), le catalogue GOG, Lutris et Wikipédia, tant qu'aucune correspondance n'est assez sûre
    if best_of(&all) < 0.8 {
        all.extend(igdb::search(title));
    }
    if best_of(&all) < 0.8 {
        all.extend(gog_search(title));
    }
    if best_of(&all) < 0.8 {
        all.extend(lutris_search(title));
    }
    if best_of(&all) < 0.8 {
        all.extend(wiki_search(title));
    }
    all.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    // On écarte les résultats sans rapport, sauf s'il n'y a rien d'autre
    let keep = all.iter().filter(|c| c.score >= 0.35).count().max(all.len().min(3));
    all.truncate(keep.min(6));
    all
}

fn save_art(game_id: &str, name: &str, bytes: &[u8]) -> bool {
    let dir = paths::art_dir().join(paths::safe_id(game_id));
    std::fs::create_dir_all(&dir).is_ok() && std::fs::write(dir.join(name), bytes).is_ok()
}

/// Taille (largeur, hauteur) d'une image JPEG ou PNG, sans la décoder.
pub fn image_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() > 24 && b.starts_with(&[0x89, b'P', b'N', b'G']) {
        let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
        return Some((w, h));
    }
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = b[i + 1];
        if m == 0xFF {
            i += 1;
            continue;
        }
        if (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
            let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
            let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
            return Some((w, h));
        }
        if m == 0x01 || (0xD0..=0xD8).contains(&m) {
            i += 2;
            continue;
        }
        i += 2 + u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
    }
    None
}

/// Vrai pour une image nettement plus haute que large (une vraie jaquette, 2:3).
fn is_portrait(b: &[u8]) -> bool {
    image_size(b).map_or(false, |(w, h)| w > 0 && h * 100 >= w * 120)
}

/// Adresses des images d'un jeu d'après l'API du magasin Steam (sans clé).
/// Les jeux récents ont des images à chemin "haché" que l'ancien CDN ne connaît pas.
fn steam_assets(appid: u64) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let input = format!(
        r#"{{"ids":[{{"appid":{appid}}}],"context":{{"language":"french","country_code":"FR","steam_realm":1}},"data_request":{{"include_assets":true}}}}"#
    );
    let url = format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1?input_json={}", url_encode(&input));
    let Some(v) = get_json(&url) else { return out };
    let assets = &v["response"]["store_items"][0]["assets"];
    let format = assets["asset_url_format"].as_str().unwrap_or("");
    if format.is_empty() {
        return out;
    }
    if let Some(map) = assets.as_object() {
        for (k, val) in map {
            if let Some(file) = val.as_str().filter(|f| f.contains('.') && !f.contains("${")) {
                let url = format!("https://shared.fastly.steamstatic.com/store_item_assets/{}", format.replace("${FILENAME}", file));
                out.insert(k.clone(), url);
            }
        }
    }
    out
}

/// Première image téléchargeable parmi ces adresses et qui passe le test.
fn first_image(urls: &[String], ok: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    urls.iter().filter_map(|u| get_bytes(u)).find(|b| ok(b))
}

fn art_stamp(art: &mut Art) {
    art.v = ART_VERSION;
    art.rev = paths::now();
}

fn download_steam_art(game_id: &str, appid: u64, fallback_header: &str) -> Art {
    let cdn = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}");
    let assets = steam_assets(appid);
    let asset = |k: &str| assets.get(k).cloned();
    let (c_cover, c_hero, c_logo) = steam::cached_art(appid);
    let local = |p: Option<std::path::PathBuf>| p.and_then(|p| std::fs::read(p).ok());

    // Jaquette : on ne garde qu'une image verticale ; sinon l'en-tête paysage, signalé comme tel
    let mut cover_portrait = true;
    let mut cover = local(c_cover).filter(|b| is_portrait(b));
    if cover.is_none() {
        let urls: Vec<String> = [asset("library_capsule_2x"), asset("library_capsule"), Some(format!("{cdn}/library_600x900_2x.jpg")), Some(format!("{cdn}/library_600x900.jpg"))]
            .into_iter()
            .flatten()
            .collect();
        cover = first_image(&urls, is_portrait);
    }
    if cover.is_none() {
        cover_portrait = false;
        let urls: Vec<String> = [asset("header_2x"), asset("header"), (!fallback_header.is_empty()).then(|| fallback_header.to_string()), Some(format!("{cdn}/header.jpg"))]
            .into_iter()
            .flatten()
            .collect();
        cover = first_image(&urls, |b| image_size(b).is_some());
    }
    let hero = local(c_hero).filter(|b| image_size(b).is_some()).or_else(|| {
        let urls: Vec<String> = [asset("library_hero"), Some(format!("{cdn}/library_hero.jpg"))].into_iter().flatten().collect();
        first_image(&urls, |b| image_size(b).is_some())
    });
    let logo = local(c_logo).filter(|b| image_size(b).is_some()).or_else(|| {
        let urls: Vec<String> = [asset("library_logo"), Some(format!("{cdn}/logo.png"))].into_iter().flatten().collect();
        first_image(&urls, |b| image_size(b).is_some())
    });
    let mut art = Art {
        cover: cover.map_or(false, |b| save_art(game_id, "cover.jpg", &b)),
        hero: hero.map_or(false, |b| save_art(game_id, "hero.jpg", &b)),
        logo: logo.map_or(false, |b| save_art(game_id, "logo.png", &b)),
        cover_portrait,
        ..Art::default()
    };
    art_stamp(&mut art);
    art
}

/// Refait les images d'un jeu Steam déjà reconnu (anciennes bibliothèques, jaquette cassée).
pub fn refresh_art(game: &mut Game) -> bool {
    if game.meta.provider != "steam" {
        return false;
    }
    let Ok(appid) = game.meta.provider_id.parse::<u64>() else { return false };
    game.meta.art = download_steam_art(&game.id, appid, "");
    true
}

/// Fiche Steam d'un jeu dont on connaît l'identifiant.
pub fn steam_candidate(appid: u64) -> Option<Candidate> {
    steam_details(appid)
}

/// Résumé de la page française de Wikipédia qui correspond à une fiche Wikidata, si elle existe.
fn french_summary(qid: &str) -> Option<String> {
    let v = get_json(&format!("https://www.wikidata.org/w/api.php?action=wbgetentities&format=json&props=sitelinks&sitefilter=frwiki&ids={qid}"))?;
    let page = v.pointer(&format!("/entities/{qid}/sitelinks/frwiki/title"))?.as_str()?;
    let v = get_json(&format!(
        "https://fr.wikipedia.org/w/api.php?action=query&format=json&prop=extracts&exintro=1&explaintext=1&exsentences=3&redirects=1&titles={}",
        url_encode(page)
    ))?;
    let text = v.pointer("/query/pages")?.as_object()?.values().next()?.get("extract")?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// La recherche Wikipédia et IGDB répondent en anglais, Lutris ne donne pas de résumé : on reprend le texte
/// français de Wikipédia quand le jeu y est, et ce que Wikipédia sait de plus (genres, développeur).
fn in_french(c: &Candidate) -> Candidate {
    let mut out = c.clone();
    let page = if c.provider == "wikipedia" {
        Some(c.id.clone())
    } else {
        wiki_search(&c.title).into_iter().find(|w| w.score >= 0.85).map(|w| {
            if out.description.is_empty() {
                out.description = w.description;
            }
            if !w.genres.is_empty() {
                out.genres = w.genres;
            }
            if out.developer.is_empty() {
                out.developer = w.developer;
            }
            w.id
        })
    };
    if let Some(text) = page.and_then(|q| french_summary(&q)) {
        out.description = text;
    }
    out
}

/// Applique un résultat de recherche à un jeu : informations et images.
pub fn apply(game: &mut Game, c: &Candidate) {
    // Une fiche GOG trouvée par recherche n'a pas de description : on la complète avec la fiche détaillée
    let translated;
    let c = if matches!(c.provider.as_str(), "igdb" | "lutris" | "wikipedia") {
        translated = in_french(c);
        &translated
    } else {
        c
    };
    let completed;
    let c = if c.provider == "gog" && (c.description.is_empty() || c.header_image.is_empty()) {
        match gog_candidate(&c.id) {
            Some(full) => {
                completed = Candidate {
                    description: if c.description.is_empty() { full.description } else { c.description.clone() },
                    header_image: if c.header_image.is_empty() { full.header_image } else { c.header_image.clone() },
                    hero_image: if c.hero_image.is_empty() { full.hero_image } else { c.hero_image.clone() },
                    ..c.clone()
                };
                &completed
            }
            None => c,
        }
    } else {
        c
    };
    let art = match c.provider.as_str() {
        "steam" => c.id.parse::<u64>().map(|id| download_steam_art(&game.id, id, &c.header_image)).unwrap_or_default(),
        "gog" | "igdb" | "lutris" => {
            let image = |url: &str| (!url.is_empty()).then(|| get_bytes(url)).flatten().filter(|b| image_size(b).is_some());
            let cover = image(&c.header_image);
            let portrait = cover.as_deref().map_or(false, is_portrait);
            let hero = image(&c.hero_image);
            let mut art = Art {
                cover: cover.map_or(false, |b| save_art(&game.id, "cover.jpg", &b)),
                hero: hero.map_or(false, |b| save_art(&game.id, "hero.jpg", &b)),
                cover_portrait: portrait,
                ..Art::default()
            };
            art_stamp(&mut art);
            art
        }
        _ => {
            let cover = (!c.header_image.is_empty()).then(|| get_bytes(&c.header_image)).flatten().filter(|b| image_size(b).is_some());
            let portrait = cover.as_deref().map_or(false, is_portrait);
            let mut art = Art { cover: cover.map_or(false, |b| save_art(&game.id, "cover.jpg", &b)), cover_portrait: portrait, ..Art::default() };
            art_stamp(&mut art);
            art
        }
    };
    game.meta = Meta {
        genres: c.genres.clone(),
        developer: c.developer.clone(),
        year: c.year,
        description: c.description.clone(),
        provider: c.provider.clone(),
        provider_id: c.id.clone(),
        confidence: c.score,
        art,
    };
}

/// Complète un jeu Steam ou Epic qui n'a pas encore de métadonnées. Renvoie vrai si quelque chose a changé.
pub fn enrich(game: &mut Game) -> bool {
    if !game.meta.provider.is_empty() {
        return false;
    }
    let gog_id = game.id.strip_prefix("gog:").map(str::to_string);
    let cand = match &game.launch {
        _ if gog_id.is_some() => gog_candidate(gog_id.as_deref().unwrap_or("")).or_else(|| search(&game.title).into_iter().find(|c| c.score >= 0.85)),
        Launch::Steam { appid } => steam_candidate(*appid).map(|mut c| {
            c.score = 1.0;
            c
        }),
        _ => search(&game.title).into_iter().find(|c| c.score >= 0.85),
    };
    match cand {
        Some(c) => {
            apply(game, &c);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_resultats_de_lutris() {
        let v = serde_json::json!({ "results": [
            { "name": "Autre Jeu", "slug": "autre-jeu", "year": 2001, "coverart": "https://lutris.net/b.jpg" },
            { "name": "Luigi's Mansion 3", "slug": "luigis-mansion-3", "year": 2019, "coverart": "https://lutris.net/a.jpg" },
            { "name": "Sans jaquette", "slug": "sans", "year": 2000, "coverart": null },
        ] });
        let l = lutris_candidates(&v, "Luigi's Mansion 3");
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].id.as_str(), l[0].year, l[0].header_image.as_str()), ("luigis-mansion-3", Some(2019), "https://lutris.net/a.jpg"));
    }

    #[test]
    fn nettoie_les_noms_de_fichiers() {
        assert_eq!(clean_title("HollowKnight_portable"), "Hollow Knight");
        assert_eq!(clean_title("hollow_knight"), "hollow knight");
        assert_eq!(clean_title("BeamNG.drive"), "BeamNG drive");
        assert_eq!(clean_title("Some.Game.v1.2.3 (GOG)"), "Some Game");
    }

    #[test]
    fn developpe_les_sigles_et_les_chiffres_romains() {
        assert_eq!(expand_title("GTA6").as_deref(), Some("Grand Theft Auto 6"));
        assert_eq!(expand_title("gta VI").as_deref(), Some("Grand Theft Auto vi"));
        assert_eq!(expand_title("RDR2").as_deref(), Some("Red Dead Redemption 2"));
        assert_eq!(expand_title("Portal 2"), None);
        assert_eq!(similarity("Grand Theft Auto 6", "Grand Theft Auto VI"), 1.0);
    }

    #[test]
    fn devine_le_titre_depuis_le_dossier() {
        // Chemins construits avec le séparateur du système (le test tourne aussi sous Linux et macOS)
        let path = |parts: &[&str]| parts.join(std::path::MAIN_SEPARATOR_STR);
        assert_eq!(guess_title(&path(&["D:", "Jeux", "HollowKnight_portable", "game.exe"])), "Hollow Knight");
        assert_eq!(guess_title(&path(&["D:", "Jeux", "Celeste", "Celeste.exe"])), "Celeste");
    }

    #[test]
    fn lit_la_fiche_gog() {
        // Réponse réelle de l'API publique de GOG, abrégée
        let v: Value = serde_json::from_str(r#"{
            "description": "Robert Foster est un <b>simple</b> &eacute;tranger.<br>Il doit sauver la ville.&nbsp;Un classique.",
            "_links": {
                "boxArtImage": {"href": "https://images.gog-statics.com/box.jpg"},
                "backgroundImage": {"href": "https://images.gog-statics.com/bg.jpg"},
                "galaxyBackgroundImage": {"href": "https://images.gog-statics.com/galaxy.jpg"}
            },
            "_embedded": {
                "product": {"title": "Beneath a Steel Sky (1994)", "globalReleaseDate": "1994-04-11T00:00:00+0000"},
                "developers": [{"name": "Revolution Software"}],
                "tags": [{"name": "SF"}, {"name": "Aventure"}, {"name": "Point-and-click"}, {"name": "Autre"}]
            }
        }"#).unwrap();
        let c = gog_candidate_from(&v, "1207658695").unwrap();
        assert_eq!((c.provider.as_str(), c.id.as_str()), ("gog", "1207658695"));
        assert_eq!(c.year, Some(1994));
        assert_eq!(c.developer, "Revolution Software");
        assert_eq!(c.genres, ["SF", "Aventure", "Point-and-click"]);
        assert_eq!(c.header_image, "https://images.gog-statics.com/box.jpg");
        assert_eq!(c.hero_image, "https://images.gog-statics.com/galaxy.jpg", "la bannière Galaxy passe avant l'image de fond simple");
        assert!(!c.description.contains('<') && c.description.contains("simple") && c.description.contains("sauver la ville. Un classique"), "{}", c.description);
        // Un numéro qui n'est pas un nombre n'interroge jamais le réseau
        assert!(gog_candidate("../x").is_none() && gog_candidate("").is_none());
        // Texte long : coupé proprement avec « … »
        let long = plain_text(&"mot ".repeat(300), 50);
        assert!(long.ends_with('…') && long.chars().count() <= 51, "{long}");
    }

    #[test]
    fn lit_la_recherche_gog() {
        let v: Value = serde_json::from_str(r#"{"products": [
            {"id": "1308320804", "productType": "game", "title": "Hollow Knight", "releaseDate": "2017.02.24", "developers": ["Team Cherry"],
             "genres": [{"name": "Action"}, {"name": "Aventure"}], "coverVertical": "https://images.gog-statics.com/v.jpg", "galaxyBackgroundImage": "https://images.gog-statics.com/g.jpg"},
            {"id": "1", "productType": "pack", "title": "Hollow Knight: Pack"},
            {"id": "1207658695", "productType": "game", "title": "Beneath a Steel Sky (1994)", "releaseDate": "1994.04.11"}
        ]}"#).unwrap();
        let r = gog_search_from(&v, "Hollow Knight");
        assert_eq!(r.len(), 2, "les packs sont écartés");
        assert_eq!((r[0].id.as_str(), r[0].year, r[0].developer.as_str()), ("1308320804", Some(2017), "Team Cherry"));
        assert!(r[0].score > 0.99, "titre identique : {}", r[0].score);
        assert_eq!(r[0].genres, ["Action", "Aventure"]);
        assert_eq!(r[0].header_image, "https://images.gog-statics.com/v.jpg");
        let r2 = gog_search_from(&v, "Beneath a Steel Sky");
        assert!(r2.iter().find(|c| c.id == "1207658695").unwrap().score > 0.99, "l'année entre parenthèses ne gêne pas la comparaison");
        assert!(gog_search_from(&Value::Null, "x").is_empty());
    }

    #[test]
    fn compare_les_titres() {
        assert!(similarity("Hollow Knight", "hollow knight") > 0.99);
        assert!(similarity("Hollow Knight", "Hollow Knight: Silksong") < 0.85);
        assert!(similarity("BeamNG drive", "BeamNG.drive") > 0.9);
    }
}
