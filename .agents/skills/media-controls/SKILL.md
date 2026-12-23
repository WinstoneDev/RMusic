---
name: media-controls
description: Touches multimédia et intégration système : SMTC Windows, Now Playing macOS, MPRIS Linux.
---

- Évalue d'abord ce que la webview fournit nativement, pour éviter deux contrôles en double.
- Sinon, évalue la crate souvlaki (maintenance, licence) avant de l'ajouter.
- Une interface Rust unique, une implémentation par OS.
- Teste : lecture, pause, suivant, précédent, métadonnées, pochette.
