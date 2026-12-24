<div align="center">

# RMusic

**Lecteur de bureau open source multisource (bibliothèque audio locale + intégration YouTube Music) en Rust & Tauri 2.**

[![Platform](https://img.shields.io/badge/platform-Windows%2011%20%7C%20macOS%20(wip)%20%7C%20Linux%20(wip)-1f45c4)](#plateformes-et-prérequis)
[![Stack](https://img.shields.io/badge/stack-Rust%20%7C%20Tauri%202%20%7C%20Vanilla%20JS-4a1525)](#architecture)
[![Version](https://img.shields.io/badge/version-0.3.0.0%20(beta%20locale)-8f1d38)](CHANGELOG.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

*Projet indépendant, non officiel et sans affiliation avec Google ou YouTube.*

</div>

---

## Aperçu

RMusic vise à offrir une **interface musicale desktop unifiée** (façon lecteur audio natif, sans interface vidéo au premier plan) reposant sur une architecture **multisource** :

- **`LocalAudioProvider`** : moteur de lecture audio local complet (MP3, FLAC, M4A, AAC, WAV, OGG, Opus), bibliothèque persistante, métadonnées & pochettes intégrées (`data:` URI), recherche, file d'attente, historique, reprise de lecture, paroles synchronisées **LRC** et contrôles multimédias Windows (SMTC).
- **`YouTubeMusicProvider`** :
  - Catalogue (recherche, playlists personnelles et pistes) via l'API officielle **YouTube Data API v3** (`youtube.readonly`, OAuth PKCE S256, jeton conservé **en mémoire Rust uniquement**).
  - Lecture via le client web officiel `music.youtube.com` hébergé dans une WebView dédiée (profil WebView2 persistant, préchauffée en arrière-plan après l'ouverture du Studio, aucune lecture de cookies ni extraction de flux).

> **État actuel (`0.1.8.1`, branche `ytm-session-bridge`)**
> Le prototype est fonctionnel localement sous Windows 11 (empaqueté en MSIX de test). Aucune release publique n'est encore publiée.

---

## Captures d'écran

<!-- Ajouter des captures anonymisées dans docs/screenshots/ avant publication publique -->
*Emplacement prévu : `docs/screenshots/studio-home.png`, `docs/screenshots/studio-listening.png`, `docs/screenshots/studio-settings.png`.*

---

## Fonctionnalités

### Audio local
- Lecture **MP3, FLAC, M4A, AAC, WAV, OGG, Opus** (`symphonia`).
- Import de fichiers et de dossiers ; la suppression d'un titre de la bibliothèque ne supprime jamais le fichier sur disque.
- Extraction des métadonnées et pochettes (validées par octets magiques JPEG/PNG/WebP, bornées en taille, servies en `data:` URI conforme à la CSP).
- Contrôles complets : lecture/pause, précédent/suivant, seek, volume, muet, aléatoire, répétition.
- Historique d'écoute et reprise après redémarrage (persistance atomique dans le dossier applicatif de l'OS).
- Paroles synchronisées au format **LRC** avec défilement sur la ligne active.
- Intégration aux touches multimédias Windows 11 (**SMTC**).

### YouTube Music (non officiel)
- OAuth Google Desktop (PKCE S256, portée unique `https://www.googleapis.com/auth/youtube.readonly`).
- Recherche, parcours des playlists et chargement de leurs titres (transport HTTPS Rustls strict, hôtes et chemins limités).
- Pont de lecture sur `music.youtube.com` (préchauffage en arrière-plan, ouverture unique si déconnecté, masquage automatique après connexion, bascule de piste sans popup `beforeunload`).
- Page **Accueil** (playlists YouTube réelles, historique local récent, titres locaux).
- Page **Paramètres** (qualité audio persistante `settings.json` réappliquée au lecteur en arrière-plan, gestion de la session YouTube Music).

### Interface Studio (`ui/`)
- Vanilla HTML / CSS / ES Modules (aucun framework ni bundler).
- CSP stricte (aucun `<style>`, aucun `style=""`, aucune ressource distante en JS).
- Navigation latérale, vue Écoute (grande pochette), mini-lecteur permanent et file d'attente latérale.

---

## Architecture

```text
RMusic/
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs              # Point d'entrée Tauri, commandes IPC et cycle de vie
│   │   ├── provider.rs         # Interface multisource & capacités (capabilities)
│   │   ├── audio_engine.rs     # Moteur audio local
│   │   ├── local_library.rs    # Bibliothèque locale persistante, tags & pochettes
│   │   ├── local_commands.rs   # Commandes IPC audio local & lecteur unifié
│   │   ├── lyrics.rs           # Parseur LRC / paroles texte
│   │   ├── auth.rs / oauth.rs  # OAuth PKCE S256 en mémoire (youtube.readonly)
│   │   ├── https.rs / api.rs   # Client HTTPS Rustls strict (YouTube Data API & vignettes)
│   │   ├── ytm.rs              # Scripts fixes, allowlist de navigation & parsing du snapshot
│   │   ├── ytm_session.rs      # WebView dédiée music.youtube.com & settings.json
│   │   ├── commands.rs         # Commandes IPC YouTube / Studio
│   │   ├── window.rs           # Fenêtre Studio & allowlist d'URL locale
│   │   └── platform/           # Code spécifique OS (Windows)
│   ├── capabilities/           # Permissions Tauri minimales
│   ├── permissions/studio.toml # Liste fermée des commandes autorisées
│   └── tauri.conf.json         # Configuration Tauri & CSP stricte
├── ui/                         # Interface Studio (studio.html, styles.css, app.js, client.js…)
├── docs/                       # PLAN.md, DECISIONS.md, ESSAI.md, confidentialite.md
└── packaging/windows/test/     # Manifeste MSIX de test local
```

---

## Plateformes et prérequis

| Plateforme | Moteur WebView | État |
| --- | --- | --- |
| Windows 11 x64 | WebView2 Evergreen | Cible principale, prototype testé en MSIX local |
| macOS | WKWebView | À valider |
| Linux | WebKitGTK 4.1 | À valider |

### Prérequis de développement (Windows)
- **Rust** (toolchain stable)
- **Visual Studio 2022 Build Tools** (charge de travail C++)
- **Windows 10/11 SDK** (`makeappx.exe`, `signtool.exe` pour l'empaquetage MSIX de test)
- **Node.js** (pour les tests UI hors ligne)
- *(Optionnel, pour les playlists/recherches YouTube)* : un fichier `oauth-desktop.json` (client OAuth Desktop Google Cloud avec `youtube.readonly`) placé dans `%LOCALAPPDATA%\RMusic\oauth-desktop.json`. Ce fichier est strictement hors du dépôt.

---

## Compiler et tester

```powershell
# Vérifications Rust
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --locked --offline --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --locked --offline --manifest-path src-tauri/Cargo.toml

# Tests UI hors ligne
node ui/tests/search.test.js
node ui/tests/playlists.test.js

# Build de l'exécutable
cargo build --locked --offline --manifest-path src-tauri/Cargo.toml
```

---

## Sécurité et vie privée

- **Aucun secret ni jeton** dans le dépôt, les journaux ou le JS.
- **Jeton OAuth `youtube.readonly`** en mémoire du processus Rust uniquement (aucun stockage disque, aucun renouvellement demandé).
- **Aucune lecture de cookies**, aucun blocage de publicités, aucun téléchargement ni extraction de flux audio YouTube.
- **La page distante** (`music.youtube.com`) n'a accès à aucune commande Tauri.
- Voir [SECURITY.md](SECURITY.md) et [docs/confidentialite.md](docs/confidentialite.md).

---

## Documentation

- [Plan et tâches](docs/PLAN.md)
- [Décisions d'architecture](docs/DECISIONS.md)
- [Journal des changements](CHANGELOG.md)
- [Guide de contribution](CONTRIBUTING.md)
- [Règles du dépôt](AGENTS.md)

---

## Licence

Distribué sous licence [MIT](LICENSE). La licence couvre uniquement le code original des contributeurs et ne confère aucun droit sur YouTube, YouTube Music, leurs marques ou leur catalogue.
