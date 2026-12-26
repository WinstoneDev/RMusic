<div align="center">

<img src="src-tauri/icons/icon.png" width="96" alt="">

# RMusic

**Lecteur de musique de bureau open source, sans compte, en Rust & Tauri 2.**

[![Plateformes](https://img.shields.io/badge/plateformes-Windows%20%7C%20macOS%20%7C%20Linux-1f45c4)](#télécharger)
[![Stack](https://img.shields.io/badge/stack-Rust%20%7C%20Tauri%202%20%7C%20Vanilla%20JS-4a1525)](#architecture)
[![Version](https://img.shields.io/badge/version-0.9.0-8f1d38)](https://github.com/WinstoneDev/RMusic/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

*Projet indépendant, non officiel et sans affiliation avec Google ou YouTube.*

<img src="docs/images/accueil.png" width="900" alt="Accueil de RMusic : reprise du dernier titre, écoutes récentes et playlists">

</div>

---

## Aperçu

RMusic cherche et lit de la musique dans une interface de bureau native, sans fenêtre vidéo ni compte à connecter.

- **YouTube Music, sans compte** : recherche, tendances et lecture des titres publics, sans compte, clé ni cookie Google. Pas de téléchargement, pas de contournement de DRM ou de Premium.
- **Bibliothèque personnelle** : favoris, playlists et historique gardés sur votre ordinateur.
- **Fichiers audio locaux** : le moteur de lecture existe, mais l'import n'est pas encore accessible dans l'interface.

> **Usage non officiel.** L'accès à YouTube Music est contraire aux conditions d'utilisation de YouTube. Il peut cesser de fonctionner à tout moment.

| Recherche | Écoute |
| --- | --- |
| ![Résultats de recherche avec favoris, playlists et file d'attente](docs/images/recherche.png) | ![Vue Écoute avec grande pochette](docs/images/ecoute.png) |

<sub>Interface réelle, remplie avec des titres, des artistes et des pochettes fictifs.</sub>

---

## Télécharger

| Système | Fichier |
| --- | --- |
| Windows 64 bits | [Installateur x64](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-windows-x64-setup.exe) |
| Windows 32 bits | [Installateur x86](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-windows-x86-setup.exe) |
| Windows ARM | [Installateur ARM64](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-windows-arm64-setup.exe) |
| macOS, puce Apple (M1 et suivantes) | [Image disque ARM](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-macos-arm64.dmg) |
| macOS, processeur Intel | [Image disque Intel](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-macos-intel.dmg) |
| Linux x86_64 | [AppImage](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-linux-x64.AppImage) · [deb](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-linux-x64.deb) · [rpm](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-linux-x64.rpm) |
| Linux ARM64 | [AppImage](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-linux-arm64.AppImage) · [deb](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-linux-arm64.deb) · [rpm](https://github.com/WinstoneDev/RMusic/releases/download/v0.9.0/RMusic-0.9.0-linux-arm64.rpm) |

Les fichiers ne sont pas signés par un éditeur reconnu, le système affiche donc un avertissement au premier lancement :

- **Windows** : dans la fenêtre SmartScreen, choisissez **Informations complémentaires**, puis **Exécuter quand même**.
- **macOS** : ouvrez le `.dmg` et glissez RMusic dans **Applications**. Si macOS bloque l'ouverture, allez dans **Réglages Système → Confidentialité et sécurité** et choisissez **Ouvrir quand même**.
- **Linux** : rendez l'AppImage exécutable avec `chmod +x`, ou installez le paquet de votre distribution.

Les empreintes SHA-256 sont dans `SHA256SUMS.txt`, sur la [page de la version](https://github.com/WinstoneDev/RMusic/releases/latest).

---

## Fonctionnalités

### Musique en ligne
- Recherche par titre ou artiste, avec chargement de résultats supplémentaires.
- Tendances musicales françaises sur l'accueil.
- Lecture, pause, déplacement, volume, muet, titre précédent et suivant, aléatoire et répétition.
- File d'attente avec passage automatique au titre suivant.

### Bibliothèque personnelle
- Favoris, playlists RMusic et historique d'écoute, stockés localement.
- Fiches artiste et album.
- Import de paroles (texte, LRC, TTML).

### Limites connues
- Après un redémarrage, un favori ou un titre de playlist doit réapparaître dans la recherche ou les tendances avant de pouvoir être relu.
- YouTube refuse parfois toute lecture pendant une session, avec le message « YouTube refuse la lecture pour le moment ». RMusic ne contourne pas ce refus ; il disparaît en général au lancement suivant.
- La touche multimédia « suivant » du clavier n'agit pas encore sur les titres en ligne.
- La liste des raccourcis affichée dans les paramètres ne correspond pas encore à tous les raccourcis réels.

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
│   │   ├── audio_engine.rs     # Moteur de lecture (flux et fichiers)
│   │   ├── local_library.rs    # Bibliothèque locale persistante, tags & pochettes
│   │   ├── local_commands.rs   # Commandes IPC audio local & lecteur unifié
│   │   ├── lyrics.rs           # Parseur LRC / paroles texte
│   │   ├── catalog.rs          # Recherche et tendances publiques, sans compte
│   │   ├── innertube.rs        # Résolution anonyme des flux audio publics
│   │   ├── stream_source.rs    # Lecture des flux par blocs, en mémoire
│   │   ├── https.rs / api.rs   # Client HTTPS strict, vignettes & erreurs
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
| Windows 11 x64 | WebView2 Evergreen | Cible principale |
| Windows x86 et ARM64 | WebView2 Evergreen | Installation et démarrage vérifiés en CI |
| macOS 11+ (ARM et Intel) | WKWebView | Démarrage vérifié en CI, écoute à valider |
| Linux x86_64 et ARM64 | WebKitGTK 4.1 | Démarrage vérifié en CI, écoute à valider |

### Prérequis de développement (Windows)
- **Rust** (toolchain stable)
- **Visual Studio 2022 Build Tools** (charge de travail C++)
- **Windows 10/11 SDK** (`makeappx.exe`, `signtool.exe` pour l'empaquetage MSIX de test)
- **Node.js** (pour les tests UI hors ligne)

---

## Compiler et tester

```powershell
# Vérifications Rust
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml

# Tests UI hors ligne
# Les 12 suites sont lancées par la commande de .github/workflows/ci.yml

# Compiler et lancer l'application
cargo run --locked --manifest-path src-tauri/Cargo.toml
```

---

## Sécurité et vie privée

- **Aucun secret ni jeton** dans le dépôt, les journaux ou le JS.
- **Aucun compte, clé ou jeton Google** : voir [D25](docs/DECISIONS.md#d25).
- **Aucune lecture de cookies**, aucun blocage de publicités, aucun téléchargement. L'adresse des flux ne quitte pas le moteur Rust.
- **La page distante** (`music.youtube.com`) n'a accès à aucune commande Tauri.
- Voir [SECURITY.md](SECURITY.md) et [docs/confidentialite.md](docs/confidentialite.md).

---

## Documentation

- [Plan et tâches](docs/PLAN.md)
- [Décisions d'architecture](docs/DECISIONS.md)
- [Journal des changements](CHANGELOG.md)
- [Guide de contribution](CONTRIBUTING.md)
- [Règles du dépôt](docs/REGLES.md)

---

## Licence

Distribué sous licence [MIT](LICENSE). La licence couvre uniquement le code original des contributeurs et ne confère aucun droit sur YouTube, YouTube Music, leurs marques ou leur catalogue.
