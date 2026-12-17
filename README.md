<div align="center">

<img src="icons/icon.png" width="96" alt="Orbit">

# Orbit

**Un launcher de jeux plein écran, pilotable entièrement à la manette.**
Steam, Epic et tes jeux perso au même endroit, avec leurs infos retrouvées automatiquement à partir du titre. Aucun compte, aucune clé d'API.

![Licence MIT](https://img.shields.io/badge/licence-MIT-white?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2021-white?style=flat-square&logo=rust&logoColor=black)
![Tauri 2](https://img.shields.io/badge/Tauri-2-white?style=flat-square)
![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-white?style=flat-square)

<img src="docs/accueil.png" alt="Écran d'accueil d'Orbit" width="860">

</div>

## Pourquoi Orbit

Les launchers de chaque boutique ont leur propre interface, rarement pensée pour un canapé. Orbit les réunit dans une seule bibliothèque sobre, lisible de loin et utilisable sans clavier ni souris.

- **Toute ta bibliothèque au même endroit** : jeux Steam installés, jeux Epic installés, et n'importe quel `.exe` que tu ajoutes à la main.
- **100 % manette** : navigation à la croix directionnelle ou au stick, raccourcis sur les boutons, plein écran par défaut.
- **Symboles de boutons adaptés** : Xbox, PlayStation, Switch ou Steam Controller détectés tout seuls, affichés en blanc.
- **Infos retrouvées par le titre** : genre, éditeur, année, description, jaquette et bannière.
- **Sans clé, sans compte** : les sources sont ouvertes, donc tu peux le partager à des amis sans rien configurer.
- **Lecture seule** : Orbit lit les dossiers de Steam et d'Epic, il ne modifie jamais tes jeux.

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
| Valider, jouer | A / ✕ / A (bouton de droite) | Entrée |
| Retour | B / ○ / B | Échap |
| Détails, redétecter | X / □ / Y | X |
| Favori, trier | Y / △ / X | Y |
| Changer d'onglet | LB / RB (L1 / R1, L / R) | Q / E |
| Changer de source | LT / RT (L2 / R2, ZL / ZR) | Page ↑ / Page ↓ |
| Plein écran | | F11 |

## Comment sont trouvées les informations

Orbit n'utilise que des sources sans clé :

1. **Magasin Steam** : recherche par titre, fiche détaillée en français, jaquettes et bannières du serveur d'images de Steam.
2. **Wikipédia et Wikidata** en repli, pour les jeux absents de Steam (genre, éditeur, date de sortie, image).

Pour chaque jeu, plusieurs correspondances sont proposées avec un pourcentage de confiance (distance d'édition et recouvrement de mots). Tu valides ou tu corriges le titre, rien n'est imposé. Pour les jeux Steam et Epic, le titre vient directement de la boutique.

> Orbit n'envoie que le titre du jeu à ces services, jamais d'information sur toi ou sur ta machine.

## Installation

Il n'y a pas encore de version précompilée : il faut compiler le projet.

**Prérequis** : Windows 10 ou 11 avec WebView2 (déjà présent sur Windows 11), et [Rust](https://rustup.rs).

```powershell
git clone https://github.com/ToziBlaa/orbit.git
cd orbit
.\construire.bat
```

`construire.bat` produit `Orbit.exe` (la fenêtre) et `orbit-cli.exe` (outil en ligne de commande) à la racine du projet. Lance `Orbit.exe`. Les données (bibliothèque, images) sont enregistrées dans le dossier `data` à côté du programme, ce qui permet de déplacer Orbit ou de le copier sur une clé USB.

## Pour les développeurs

Le moteur est une bibliothèque Rust, la fenêtre est une fenêtre [Tauri 2](https://tauri.app) qui charge une interface HTML/CSS/JS sans framework, servie par un petit serveur local (`127.0.0.1`, port libre).

```
src/
  steam.rs       lecture de Steam (registre, libraryfolders.vdf, appmanifest, temps de jeu)
  epic.rs        lecture des manifestes d'Epic Games Launcher
  meta.rs        recherche par titre : Steam, Wikipédia, Wikidata, score de confiance
  launch.rs      lancement (steam://, com.epicgames.launcher://, exécutable)
  app.rs         bibliothèque, analyse en arrière-plan, sauvegarde atomique
  server.rs      API JSON locale et fichiers de l'interface
  main.rs        fenêtre Tauri en plein écran
  bin/orbit-cli.rs   serve, scan, search, guess
ui/
  input.js       manette (Gamepad API), clavier, navigation spatiale, symboles
  app.js         écrans et logique
  app.css        styles
```

Tester l'interface sans la fenêtre, dans un navigateur :

```powershell
.\serve-dev.bat          # http://127.0.0.1:7878, l'interface est relue depuis ui/
orbit-cli scan           # liste les jeux Steam et Epic trouvés
orbit-cli search "hollow knight"
```

Variables utiles : `ORBIT_DATA` (dossier des données) et `ORBIT_UI` (servir l'interface depuis le disque, sans recompiler). Une adresse comme `http://127.0.0.1:7878/#library&pad=ps` ouvre directement un écran et simule une manette, pratique pour les captures.

```powershell
cargo test --release
```

## Limites connues

- **Windows uniquement** pour l'instant.
- **Epic Games** : la lecture des manifestes est écrite d'après leur format mais n'a pas encore été testée sur une installation réelle.
- **Manette** : la détection et les symboles reposent sur la Gamepad API du navigateur intégré ; ils n'ont été vérifiés qu'au clavier.
- **Pas de clavier à l'écran** : la saisie de texte (recherche, titre, options de lancement) se fait au clavier.
- **Jeux non Steam** : seule une jaquette est récupérée, pas de bannière ni de logo.
- Les utilitaires Steam (comme Lossless Scaling) apparaissent comme des jeux ; tu peux les retirer depuis leur fiche.
- L'API du magasin Steam n'est pas documentée officiellement et peut changer.

## Crédits

- Icônes du pied de page (clavier, souris, Xbox, PlayStation, Steam) : [Font Awesome Free](https://fontawesome.com), licence CC BY 4.0. L'icône Switch est un dessin maison.
- Les noms et logos de Steam, Epic Games, Xbox, PlayStation et Nintendo appartiennent à leurs propriétaires. Orbit n'est affilié à aucun d'eux.

## Licence

[MIT](LICENSE)
