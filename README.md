<div align="center">

<img src="icons/icon.png" width="96" alt="Orbit">

# Orbit

**Un launcher de jeux sobre, pilotable à la manette, au clavier ou à la souris.**
Steam, Epic, Ubisoft Connect, GOG Galaxy, l'app EA, Heroic, Lutris et les jeux perso au même endroit, avec leurs infos retrouvées automatiquement à partir du titre. Aucun compte ni clé d'API n'est nécessaire ; IGDB peut être activé en option.

![Licence MIT](https://img.shields.io/badge/licence-MIT-white?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2021-white?style=flat-square&logo=rust&logoColor=black)
![Tauri 2](https://img.shields.io/badge/Tauri-2-white?style=flat-square)
![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-white?style=flat-square)
![Linux](https://img.shields.io/badge/Linux-Ubuntu%20%C2%B7%20Debian%20%C2%B7%20Arch-white?style=flat-square)
![macOS](https://img.shields.io/badge/macOS-exp%C3%A9rimental-white?style=flat-square)

<img src="docs/accueil.png" alt="Écran d'accueil d'Orbit" width="860">

</div>

## Pourquoi Orbit

Les launchers de chaque boutique ont leur propre interface, rarement pensée pour un canapé. Orbit les réunit dans une seule bibliothèque sobre, lisible de loin et utilisable sans clavier ni souris.

- **Toute la bibliothèque au même endroit** : jeux installés de Steam, Epic, Ubisoft Connect, GOG Galaxy, de l'app EA, de Heroic et de Lutris, et n'importe quel programme ajouté à la main (`.exe`, AppImage, `.app`, script).
- **Manette, clavier ou souris** : navigation à la croix directionnelle ou au stick, raccourcis sur les boutons. Orbit s'ouvre dans une fenêtre ; un bouton (ou F11) passe en plein écran.
- **Pas de lancement par erreur** : pour lancer un jeu, on maintient la validation une seconde, avec un halo qui part du centre de la jaquette.
- **Mises à jour intégrées** : Orbit cherche les nouvelles versions à l'ouverture, puis les installe seul ou demande avant, au choix.
- **Petits sons et animations discrets**, dont une courte animation du logo à l'ouverture, désactivables dans les réglages.
- **Batterie** des portables (niveau, éclair pendant la charge), masquée sur un PC fixe.
- **Raccourcis** listés dans les réglages ; les symboles de touches ne s'affichent qu'avec une manette.
- **Symboles de boutons adaptés** : Xbox, PlayStation, Switch ou Steam Controller détectés tout seuls, affichés en blanc.
- **Infos retrouvées par le titre** : genre, éditeur, année, description, jaquette et bannière.
- **Sans clé, sans compte** : les sources par défaut sont ouvertes, il se partage sans rien configurer. IGDB s'ajoute en option avec ses propres identifiants.
- **Lecture seule** : Orbit lit les dossiers de Steam et d'Epic et le registre d'Ubisoft Connect et de GOG et les dossiers de l'app EA, il ne modifie jamais les jeux.

## Aperçu

| Bibliothèque | Fiche d'un jeu |
| :---: | :---: |
| <img src="docs/bibliotheque.png" alt="Bibliothèque"> | <img src="docs/fiche.png" alt="Fiche d'un jeu, symboles PlayStation"> |
| **Ajout d'un jeu** | **Réglages** |
| <img src="docs/ajout.png" alt="Ajout d'un jeu avec détection du titre"> | <img src="docs/reglages.png" alt="Réglages"> |

## Commandes

| Action | Manette (Xbox / PlayStation / Switch) | Clavier |
| --- | --- | --- |
| Se déplacer | Croix directionnelle ou stick gauche | Flèches |
| Valider | A / ✕ / A (bouton de droite) | Entrée |
| **Lancer un jeu** | Maintenir A / ✕ une seconde | Maintenir Entrée une seconde |
| Retour | B / ○ / B | Échap |
| Détails, redétecter | X / □ / Y | X |
| Favori, trier | Y / △ / X | Y |
| Changer d'onglet | LB / RB (L1 / R1, L / R) | Q / E |
| Changer de source | LT / RT (L2 / R2, ZL / ZR) | Page ↑ / Page ↓ |
| Plein écran | Démarrer / Options | F11 ou le bouton en haut à droite |
| Souris | Survol = mise en avant, clic = fiche du jeu, maintenir « Jouer » = lancer, molette = rangée, bouton précédent = retour | |

## Comment sont trouvées les informations

Par défaut, Orbit n'utilise que des sources sans clé :

1. **Magasin Steam** : recherche par titre, fiche détaillée en français, jaquettes et bannières du serveur d'images de Steam.
2. **Le catalogue de GOG** (API publique, sans compte) pour les jeux absents de Steam : jaquette verticale, bannière, développeur, année, genres.
3. **Lutris** (API publique, sans compte) : jaquette verticale et année, notamment pour les jeux de console.
4. **Wikipédia et Wikidata** en dernier repli (genre, éditeur, date de sortie, image), et pour le résumé en français des fiches venues de Lutris.

Pour chaque jeu, plusieurs correspondances sont proposées avec un pourcentage de confiance (distance d'édition et recouvrement de mots). Le titre peut être validé ou corrigé, rien n'est imposé. Pour les jeux Steam et Epic, le titre vient directement de la boutique.

### IGDB (facultatif)

[IGDB](https://api-docs.igdb.com/) complète les jaquettes et les bannières, notamment pour les jeux absents de Steam. Il demande un compte Twitch avec double authentification : créer une application sur [dev.twitch.tv/console/apps](https://dev.twitch.tv/console/apps), puis coller son Client ID et son Client Secret dans **Réglages > IGDB**. Leur usage est gratuit à titre non commercial.

Les identifiants sont enregistrés en clair dans `igdb.json`, dans le dossier des données, et ne sont envoyés qu'à Twitch et IGDB. Ils suivent ce dossier s'il est copié.

> Orbit n'envoie que le titre du jeu à ces services, jamais d'information sur l'utilisateur ou sur sa machine. Seuls les identifiants IGDB, s'ils sont saisis, sont transmis à Twitch et IGDB.

## Installation

Les versions précompilées sont sur la page [Releases](https://github.com/ToziBlaa/orbit/releases) (à partir de la première version publiée).

| Système | Fichier | Remarque |
| --- | --- | --- |
| Windows 10 / 11, installateur | `Orbit-windows-x64-setup.exe` | Installe pour l'utilisateur courant, sans droits administrateur, avec raccourci et désinstallation. La bibliothèque est conservée à la désinstallation. |
| Windows 10 / 11, portable | `Orbit-windows-x64.exe` | Programme unique, à lancer directement. |
| Ubuntu, Debian et dérivés | `Orbit-linux-amd64.deb` | `sudo apt install ./Orbit-linux-amd64.deb` |
| Linux (toutes distributions) | `Orbit-linux-x86_64.AppImage` | `chmod +x` puis lancer. Se met à jour tout seul. |
| Arch Linux | `Orbit-linux-arch-x86_64.pkg.tar.zst` | `sudo pacman -U` sur le fichier, ou `makepkg -si` avec `packaging/arch/PKGBUILD`. |
| macOS (expérimental) | `Orbit-macos-apple-silicon.dmg` (M1 et plus récents) ou `Orbit-macos-intel.dmg` | Non signé : clic droit puis Ouvrir, ou `xattr -cr /Applications/Orbit.app`. Jamais testé sur un vrai Mac. |

Les fichiers Windows ne sont pas signés : SmartScreen peut avertir au premier lancement (« Informations complémentaires », puis « Exécuter quand même »).

Orbit cherche une nouvelle version à chaque ouverture. Sous Windows et en AppImage, avec les « Mises à jour automatiques », il la télécharge, vérifie son empreinte et redémarre dessus ; si la recherche dure plus que l'animation d'ouverture, une bannière propose de redémarrer, sinon l'installation se fait au lancement suivant. Sans les mises à jour automatiques, il demande : mettre à jour, plus tard, ou ne plus demander pour cette version. Pour les autres formats il ouvre la page de téléchargement. Réglages : « Mises à jour automatiques » et « Rechercher des mises à jour ».

Sons personnels : les fichiers `navigation.wav`, `default_activation.wav`, `into_game_detail.wav` et `launch_game.wav` placés dans le dossier `sounds` des données d'Orbit (`data/sounds`) remplacent les sons de l'interface. Les quatre sont nécessaires, et les mises à jour ne les touchent pas.

### Compiler soi-même

**Windows** : WebView2 (déjà présent sur Windows 11) et [Rust](https://rustup.rs).

```powershell
git clone https://github.com/ToziBlaa/orbit.git
cd orbit
.\construire.bat
```

`construire.bat` produit `Orbit.exe` (la fenêtre) et `orbit-cli.exe` (outil en ligne de commande) à la racine du projet. Les données (bibliothèque, images) sont enregistrées dans le dossier `data` à côté du programme, ce qui permet de le copier sur une clé USB.

**Linux** : installer Rust et les bibliothèques de la fenêtre, puis `cargo build --release`.

```bash
# Debian / Ubuntu
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev
# Arch
sudo pacman -S base-devel webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg libsoup3
```

Les données sont dans `~/.local/share/orbit` (Linux) ou `~/Library/Application Support/Orbit` (macOS).

## Pour les développeurs

Le moteur est une bibliothèque Rust, la fenêtre est une fenêtre [Tauri 2](https://tauri.app) qui charge une interface HTML/CSS/JS sans framework, servie par un petit serveur local (`127.0.0.1`, port libre).

```
src/
  steam.rs       lecture de Steam (registre, libraryfolders.vdf, appmanifest, temps de jeu)
  epic.rs        lecture d'Epic Games Launcher (journal des installations récent, manifestes classiques)
  stores.rs      Ubisoft Connect, GOG Galaxy et app EA (registre et dossiers Windows, en lecture seule)
  updater.rs     mises à jour depuis les Releases GitHub (téléchargement vérifié, installation au redémarrage)
  heroic.rs      Heroic Games Launcher : jeux Epic, GOG, Amazon et ajoutés à la main (JSON), lancement par lien heroic://
  lutris.rs      Lutris (Linux) : base SQLite lue en lecture seule, lancement par lien lutris:
  meta.rs        recherche par titre : Steam, GOG, Wikipédia, Wikidata, score de confiance
  launch.rs      lancement (steam://, com.epicgames.launcher://, uplay://, exécutable)
  app.rs         bibliothèque, analyse en arrière-plan, sauvegarde atomique
  server.rs      API JSON locale et fichiers de l'interface
  main.rs        fenêtre Tauri (fenêtrée, plein écran en option)
  bin/orbit-cli.rs   serve, scan, search, guess
ui/
  input.js       manette (Gamepad API), clavier, navigation spatiale, symboles
  sound.js       petits sons synthétisés
  app.js         écrans et logique
  app.css        styles
```

Tester l'interface sans la fenêtre, dans un navigateur :

```powershell
.\serve-dev.bat          # http://127.0.0.1:7878, l'interface est relue depuis ui/
orbit-cli scan           # liste les jeux Steam, Epic, Ubisoft, GOG, EA, Heroic et Lutris trouvés
orbit-cli search "hollow knight"
```

Variables utiles : `ORBIT_DATA` (dossier des données) et `ORBIT_UI` (servir l'interface depuis le disque, sans recompiler). Une adresse comme `http://127.0.0.1:7878/#library&pad=ps` ouvre directement un écran et simule une manette, pratique pour les captures.

```powershell
cargo test --release
```

## Ce qui est testé

| | État |
| --- | --- |
| Windows 11 | Utilisé au quotidien : Steam, Epic (Among Us), Ubisoft Connect (Brawlhalla), GOG (Beneath a Steel Sky) et l'app EA (Les Sims 4) testés avec de vrais jeux, manette PS5 en USB, souris, clavier. |
| Ubuntu 24.04, Debian, Arch | Compilation, tests et test de fumée dans de vraies installations ; fenêtre vue sous Ubuntu avec de vrais jeux Steam ; lecture d'une vraie base Lutris sous Ubuntu. Pas de manette testée sous Linux. |
| macOS | Compilé et testé par l'intégration continue uniquement, jamais lancé sur un Mac. |
| Manettes Xbox, Switch, Steam Controller | Détection écrite d'après les identifiants des manettes, pas encore essayée avec le vrai matériel. |

## Limites connues

- **Pas de clavier à l'écran** : la saisie de texte (recherche, titre, options de lancement) se fait au clavier.
- **Epic, Ubisoft, GOG, EA sous Linux** : leurs lanceurs officiels n'existent pas sous Linux. Orbit y lit Steam, **Heroic** (jeux Epic, GOG et Amazon installés par Heroic, jeux ajoutés à la main) et **Lutris**, ainsi que les jeux ajoutés à la main. Les lanceurs officiels d'Ubisoft Connect, de GOG Galaxy et de l'app EA ne sont lus que sous Windows. L'app EA n'est cherchée que dans les dossiers « EA Games » (les jeux installés ailleurs ne sont pas vus).
- **Heroic et Lutris** : Lutris est testé avec une vraie installation et une vraie base ; Heroic est lu d'après le format décrit dans son code source (jamais essayé avec un compte réel). Les jeux de Heroic et de Lutris se lancent par le lien du lanceur, qui doit donc être installé ; Orbit ne lit que leurs fichiers, sans rien modifier.
- **Jeux non Steam** : seule une jaquette est récupérée, pas de bannière ni de logo.
- Les utilitaires Steam (comme Lossless Scaling) apparaissent comme des jeux ; ils peuvent être retirés depuis leur fiche.
- L'API du magasin Steam n'est pas documentée officiellement et peut changer.

## Crédits

- Icônes du pied de page (clavier, souris, Xbox, PlayStation, Steam) : [Font Awesome Free](https://fontawesome.com), licence CC BY 4.0. L'icône Switch est un dessin maison.
- Les noms et logos de Steam, Epic Games, Ubisoft, GOG, EA, Xbox, PlayStation et Nintendo appartiennent à leurs propriétaires. Orbit n'est affilié à aucun d'eux.

## Licence

[MIT](LICENSE)
