# Feuille de route RMusic

Source de vérité produit et exécution, adoptée après l’audit de `0.1.8.1` (`d605a7f`) et la décision [D20](DECISIONS.md#d20) (`1A, 2A, 3B`).

## Cap produit
RMusic est une application musicale desktop centrée sur la découverte, la bibliothèque personnelle et l’organisation de l’écoute, avec une intégration YouTube **officielle et visible** conforme aux règles applicables.

## Jalons courts

| Jalon | Version | Objectif | Statut |
| --- | --- | --- | --- |
| **1 — Stabilisation** | `0.1.9.0` | Corriger la CI (`rustfmt`), réconcilier la doc (`D19`/`D20`), geler la WebView masquée, documenter et couvrir le défaut de file `handleManualNext`. | Fait (`1be51ad`) |
| **2 — Recentrage produit** | `0.2.0.0` | Retirer la musique locale de l’UI principale (gelée en Git), démarrer sur `Accueil`, simplifier la navigation, retirer le réglage trompeur de qualité audio (`tiny/medium/large/hd720`), amorcer le découpage de `ui/app.js`. | Fait (`f0b16e2`) |
| **3 — Connexion & bibliothèque auto** | `0.2.1.0` | Séparer clairement les états OAuth API et session du site, charger les playlists automatiquement dès la connexion, réduire les messages techniques. | Fait (`fe76b76`) |
| **4 — Contrôleur de lecture & file unique** | `0.2.2.0` | Extraire un `PlaybackController` indépendant du catalogue, unifier la file d’attente, confirmer les transitions de piste et corriger `handleManualNext` / erreurs de commande. | Fait (`edcb951`) |
| **5 — Nouvel Accueil musical** | `0.2.3.0` | Composer un accueil utile (reprise, playlists, favoris/sélections RMusic), extraire un historique indépendant du moteur local. | Fait (`81a2aae`) |
| **6 — Artistes, albums & enrichissement** | `0.2.4.0` | Intégrer une source de métadonnées autorisée (ex. TheAudioDB) avec cache borné, validation des images et CSP inchangée. | Fait (`d3a93b7`) |
| **7 — Bêta cohérente** | `0.3.0.0` | Finaliser la vue Écoute, accessibilité, tests de bout en bout Windows, packaging et revue de conformité avant diffusion. | Fait |

## Fonctionnalités gelées / suspendues
- **WebView YouTube Music masquée (`D19`)** : développement suspendu (`1A`).
- **Moteur audio local & paroles LRC** : gelés dans Git, à retirer de l’UI principale au Jalon 2 (`2A`).
- **Qualité audio simulée (`tiny/medium/large/hd720`)** : à supprimer de l’UI au Jalon 2.
- **Évolution OAuth au redémarrage (`D14`)** : différée (`3B`).
- **Égaliseur, fondu, visualiseur, Discord, thèmes, IA, releases macOS/Linux** : reportés (CI maintenue sur 3 OS).

## Inventaire des voies de lecture existantes (Jalon 1)
- **Active (expérimentale, suspendue)** : `src-tauri/src/ytm.rs` + `src-tauri/src/ytm_session.rs` (WebView `ytm-player` masquée).
- **Ancien lecteur embarqué** : `src-tauri/src/player.rs` (conserver pour référence/banc T04 jusqu’à validation finale du lecteur officiel visible au Jalon 2/4).
- **Moteur audio local (gelé)** : `src-tauri/src/audio_engine.rs` + `src-tauri/src/local_library.rs` + `src-tauri/src/lyrics.rs`.
