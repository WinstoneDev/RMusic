# Journal des changements

## 0.9.0 — Première version publiée : lecture directe et catalogue sans compte (D24, D25)
- **Paquets** : installateurs Windows (x64, x86, ARM64), images disque macOS (ARM, Intel), paquets Linux AppImage, deb et rpm (x86_64, ARM64), construits par `.github/workflows/release.yml`.
- **Corrigé** : les favoris, les playlists et l’historique sont conservés après la fermeture. La fenêtre s’ouvrait en mode privé et les perdait.
- **Corrigé** : certains titres ne démarraient jamais. Les renvois d’un serveur audio de YouTube vers un autre sont maintenant suivis, uniquement vers `*.googlevideo.com`.
- **Lecture** : les titres publics de YouTube sont lus par le moteur Rust, sans fenêtre YouTube ni téléchargement.
- **Catalogue** : recherche et tendances sans compte. YouTube Data API, OAuth et la connexion Google sont supprimés.
- **Retiré** : playlists, abonnements et likes YouTube. Les favoris, playlists RMusic et l’historique restent locaux.
- **Nettoyage** : l’ancienne autorisation Google enregistrée par RMusic dans Windows est effacée au démarrage.
- **Limite connue** : après un redémarrage, un favori doit réapparaître dans une recherche ou les tendances avant d’être lisible.

## 0.5.1–0.8.0 (lot en cours, `58a5336`) — Crédits artistiques, D21, rayons YouTube en lecture seule, paroles LRC/TTML & préférences indépendantes
- **Conformité Google (D21)** : documentation de la portée optionnelle `youtube.force-ssl` (`AuthScopeProfile::OptInLikesWrite`) dans [docs/DECISIONS.md](docs/DECISIONS.md). La production reste strictement en lecture seule (`youtube.readonly`, D14) ; `/youtube/v3/videos/rate` est explicitement refusé sur le transport HTTPS par défaut.
- **0.5.1 (Crédits artistiques & `- Topic`)** : modules `src-tauri/src/artist_credits.rs` et `ui/artist_credits.js` raccordés dans `ui/artist.js`, `ui/library.js` et `ui/app.js` (aperçus « À suivre », lecteur, accueil, résultats, playlists et boutons individuels cliquables pour les collaborations `feat.`). Le champ officiel `channel` reste intact sur l’objet morceau.
- **0.5.2 (Note YouTube en lecture seule)** : `src-tauri/src/youtube_ratings.rs`, endpoint `GET /youtube/v3/videos/getRating`, commande IPC `track_rating` (`can_write: false`) et bouton `#transport-yt-like` dans le mini-lecteur (`aria-pressed`, garde contre les réponses tardives par `trackRef`).
- **0.5.3 / 0.6.0 (Rayons d’accueil YouTube automatiques)** : `src-tauri/src/youtube_library.rs`, endpoints `GET /youtube/v3/videos` (`myRating=like`, `chart=mostPopular&videoCategoryId=10`) et `GET /youtube/v3/subscriptions` (`mine=true`), commandes IPC `liked_videos`, `subscriptions`, `music_trends` et chargement automatique parallèle dès la connexion avec erreurs et `Réessayer` indépendants par rayon. Purge complète à la déconnexion.
- **0.7.0 (Paroles immersives)** : `ui/lyrics_parser.js` (texte simple, LRC, Enhanced LRC, TTML mots/duos), rendu étendu dans `ui/app.js` (`data-voice`, `span.lyric-word`) et bouton d’import local (`#lyrics-import-btn` / `#lyrics-file-input`, limite 256 Ko, aucun réseau).
- **0.8.0 (Préférences indépendantes RMusic)** : `ui/recommendations.js` et carte « Préférences de découverte (indépendantes de YouTube) » dans `ui/settings.js` (persistance locale `rmusic.independent_prefs.v1`, bouton de réinitialisation complète, aucune donnée YouTube dans le calcul).
- **Tests & CI** : 11 suites UI Node exécutées dans `.github/workflows/ci.yml` (`artist_credits.test.js`, `recommendations.test.js`, `lyrics_parser.test.js`, `client-youtube.test.js` ajoutés). `cargo clippy --all-targets -- -D warnings` et `cargo fmt --check` passent ; `cargo test` reste à exécuter dans un shell disposant de MSVC (`link.exe`).

## 0.5.0 — Refonte Studio & architecture modulaire
- Intégration de la proposition `Studio.patch` et direction artistique sombre obsidienne / corail inspirée de Sonara (`ui/studio.css`, `ui/home.js`).
- Accueil illustré (bannière compacte en retour avec carte de reprise intégrée, raccourcis bibliothèque, carrousels horizontaux avec flèches conditionnelles et rangée d’artistes circulaire).
- Navigation directe dans le rail gauche vers **Favoris**, **Mes playlists** et **Historique**, plus boutons **Précédent / Suivant** dans la barre supérieure (`ui/history-nav.js`) conservant la position de défilement et le filtre sans réaffecter `Alt+flèches`.
- Page playlist personnelle dédiée avec pochette hero, compteur, boutons **Tout lire** / **Aléatoire**, filtre instantané et tri (`Ordre d’ajout`, `Titre A–Z`, `Artiste A–Z`).
- Fiche artiste enrichie (`ui/artist.js`) : portrait vérifié TheAudioDB vs monogramme, puces de métadonnées (genre, style, pays, année), biographie repliable (`<details>`) et titres correspondants de la bibliothèque personnelle.
- Vue Paramètres structurée (`ui/settings.js`) : statuts distincts (autorisation catalogue en mémoire vs session du site de lecture), aide-mémoire des raccourcis clavier (`<kbd>`) et rappel de confidentialité.
- Découpage progressif de `ui/app.js` vers `ui/dom.js`, `ui/history-nav.js`, `ui/home.js`, `ui/library.js`, `ui/artist.js` et `ui/settings.js` (≈ 400 lignes extraites), sans nouvelle dépendance ni assouplissement CSP.
- Suite de tests UI enrichie (`ui/tests/history-nav.test.js` ajoutée à la CI).
- Voir [docs/STUDIO.md](docs/STUDIO.md) pour le détail de l’audit et des points restants.

## 0.4.7 — Accueil enrichi & filtre instantané en bibliothèque
- Ajout des sections **`Vos playlists RMusic`** et **`Artistes écoutés`** (déduits des favoris et écoutes qualifiées, clic vers la fiche artiste) sur l’Accueil (`ui/app.js`).
- Menu contextuel (`clic droit` / `Shift+F10`) activé aussi sur les cartes `Récemment écoutés` de l’Accueil.
- Ajout d’un **filtre instantané** (`input type="search"`) dans les onglets `Historique` et `Favoris` (recherche titre/artiste/album avec préservation du focus).

## 0.4.6 — Glisser-déposer dans la file & Menu contextuel accessible
- Réorganisation par **glisser-déposer** des entrées de la file d’attente (`queue.move` + persistance de session + annonce `#live-status`), en complément des contrôles clavier existants.
- **Menu contextuel** accessible (`clic droit`, `ContextMenu` ou `Shift+F10`) sur les pistes de la recherche, des playlists, de l’historique, des favoris et de la file : *Lire maintenant*, *Lire ensuite*, *Ajouter à la fin*, *Favoris*, *Ajouter à une playlist RMusic* et *Voir la fiche artiste*. Navigation clavier complète (`↑`/`↓`/`Home`/`End`/`Échap`), sans aucun style inline (conforme CSP).

## 0.4.5 — Raccourcis clavier de lecture accessibles
- Ajout de raccourcis clavier dans `ui/app.js` respectant WCAG 2.2 AA (désactivés dans les champs de saisie et ne détournent pas `Espace` sur un bouton/lien) :
  - `Espace` : lecture / pause
  - `Ctrl+K` : focus recherche
  - `Alt+→` / `Alt+←` : suivant / précédent dans la file RMusic
  - `Ctrl+Shift+L` : afficher / masquer la file
  - `Ctrl+Shift+S` : aléatoire
  - `Ctrl+Shift+R` : répétition (`off` / `all` / `one`)
  - `Échap` : quitter la vue Écoute

## 0.4.4 — Playlists personnelles RMusic
- Nouveau module ES pur `ui/personal_playlists.js` : création, renommage, suppression et gestion de playlists personnelles locales persistées (sans jeton OAuth ni URL brute), dédoublonnées par `trackId`.
- Nouvel onglet accessible **`Mes playlists`** dans la vue Bibliothèque (`ui/app.js`, `ui/styles.css`) avec création/renommage en ligne, suppression, ouverture et **Tout lire** vers la file RMusic.
- Sélecteur compact **`+ Playlist`** sur les résultats de recherche, playlists, historique et favoris.
- Nouvelle suite hors ligne `ui/tests/personal_playlists.test.js` intégrée à `.github/workflows/ci.yml`.

## 0.4.3 — Enchaînement automatique fiable en fin de piste
- Correction de `advance_ended_seq` (`src-tauri/src/ytm_session.rs`) : détection de la fin naturelle même lorsque YouTube Music passe directement à une autre piste entre deux polls (autoplay).
- Correction de `READ_SCRIPT` (`src-tauri/src/ytm.rs`) : priorité à `v.ended` lorsque `playerState` retourne temporairement `2` (pause).
- Vérifié en conditions réelles dans `rmusic.exe`.

## 0.4.2 — Accueil dynamique & Bibliothèque complète (Historique / Favoris)
- L’accueil affiche désormais les véritables **écoutes récentes qualifiées** (`libraryStore.getRecent()`) avec pochettes et reprise en file RMusic au lieu de l’ancien `uiState.localHistory`.
- Ajout des onglets accessibles **`Historique`** et **`Favoris`** dans la vue Bibliothèque (`ui/app.js`, `ui/styles.css`) pour consulter l’intégralité des favoris (non limités aux 6 de l’accueil) et des écoutes avec **dates formatées** (`playedAt` / `addedAt`), lien fiche artiste, action **Lire ensuite** (`↳`) et bouton **Vider l’historique**.
- Liens `Voir tout` sur les sections `Vos favoris` et `Récemment écoutés` de l’accueil.

## 0.4.1 — Identité stable `trackId`, écoutes qualifiées & reprise de session
- Ajout d’une identité musicale stable et opaque `trackId` (SHA-256 tronqué `yt_<32 hex>`, `loc_<track_ref>`) dans Rust (`api.rs`, `commands.rs`, `provider.rs`, `local_library.rs`, `ytm_session.rs`) sans jamais exposer le `video_id` brut au Studio.
- Dédoublonnage des favoris et de l’historique basé sur `trackId` (avec repli `trackRef`) dans `ui/history.js`.
- Qualification réelle des écoutes dans `ui/playback.js` (30 s ou 50 % pour les titres `< 60 s`, ignorant clic simple, pause, saut `seek > 5 s` et autre piste) ; suppression de l’enregistrement immédiat dans `onTrackSelected`.
- Permutation aléatoire **Fisher-Yates** stable (aperçu constant, respect de `playNext`, fin en `repeat=off`, nouveau mélange en `repeat=all`).
- Corrélation stricte des fins naturelles de piste via `ended_track_id` et `ended_cause` (`"natural"`).
- Reprise de session persistante (`saveSession` / `loadSession` / `clearSession` dans `ui/history.js`) sans lecture automatique ni jeton OAuth.
- Correction de relecture : `prevTrackId` dans `ui/app.js` n’est repris que si le snapshot correspond au même morceau.

## 0.3.0.0 — Première bêta locale cohérente (Jalons 1 à 7)
- Consolidation de la feuille de route issue de l’audit (`d605a7f`) : CI verte (`rustfmt`), décisions `D19`/`D20` (`1A, 2A, 3B`), `docs/ROADMAP.md`, recentrage sur `Accueil`, retrait de `Musique locale` et de la qualité audio simulée, chargement automatique des playlists, priorité de la file RMusic (`handleManualNext`), erreurs `player_control` honnêtes, nouvel `Accueil` musical et module `TheAudioDB` lecture seule (`src-tauri/src/metadata.rs`).
- Packaging et vérification Windows MSIX **`0.3.0.0`**.
- **Rappel avant distribution publique** : finaliser la validation de conformité du lecteur officiel visible (`D20`/`1A`), la vérification Google Cloud OAuth et les captures d’écran anonymisées.

### 0.2.4.0 — Jalon 6 · Enrichissement métadonnées TheAudioDB
- Ajout de `src-tauri/src/metadata.rs` : client lecture seule HTTPS (redirections et proxy auto désactivés, aucun jeton Google transmis, corps borné à 256 Kio, cache mémoire borné à 128 entrées).
- Normalisation des suffixes YouTube (`- Topic`, `Official`, `VEVO`, parenthèses), correspondance stricte du nom d’artiste (rejet des associations ambiguës) et allowlist fermée des hôtes d’images (`www.theaudiodb.com`, `r2.theaudiodb.com`).
- Tests unitaires hors ligne couvrant la normalisation, l’allowlist, la validation stricte et les réponses malformées/surdimensionnées.

### 0.2.3.0 — Jalon 5 · Nouvel Accueil musical
- En-tête d’accueil sobre (`Bonjour` / `Bonsoir`) avec raccourci direct `Explorer` (`ui/app.js`, `ui/styles.css`).
- Section `Reprendre l’écoute` (1 clic vers la vue `Écoute`, sans recharger le morceau courant).
- Affichage conditionnel des sections (`Vos playlists`, `Récemment écoutés`) sans bloc vide inutile ni affirmation de persistance non garantie.

### 0.2.2.0 — Jalon 4 · Priorité de la file unique & erreurs honnêtes
- Correction de `handleManualNext()` (`ui/app.js`) : la file d’attente RMusic est désormais systématiquement prioritaire sur la commande `next` du fournisseur ; aucune avance silencieuse en cas d’échec ou de file vide.
- Correction de `player_control` (`src-tauri/src/local_commands.rs`) : ne plus ignorer l’échec de `ytm.send_command(...)` (retourne `Err("player")` au lieu d’un faux succès).
- Inversion et enrichissement du test de régression `ui/tests/queue-priority.test.js` (priorité file, file vide, échec de sélection).

### 0.2.1.0 — Jalon 3 · Connexion & bibliothèque automatique
- Chargement automatique unique des playlists dès que l’autorisation catalogue est active (`playlistsAutoLoadedForSession` dans `ui/app.js`, réinitialisé à la déconnexion).
- Libellé de compte honnête et distinct de la session du site (`Bibliothèque disponible` / `Connexion en cours…` / `Non connecté`).
- Remplacement du bouton manuel initial `Charger les playlists` par `Actualiser` (affiché uniquement après chargement si la bibliothèque est réellement vide).

### 0.2.0.0 — Jalon 2 · Recentrage produit
- Démarrage direct sur `Accueil` au lieu de `Musique locale` (`ui/app.js`, `ui/studio.html`).
- Navigation latérale simplifiée (`Accueil`, `Explorer`, `Historique`, `Paramètres`) : retrait de `Musique locale` et des boutons d’import fichiers/dossiers de l’interface principale (moteur local gelé dans Git, `D20`/`2A`).
- Retrait du réglage trompeur de qualité audio (`tiny/medium/large/hd720`) et des affirmations infondées sur l’abonnement Premium dans `Paramètres`.
- Distinction explicite entre l’autorisation catalogue (en mémoire) et la session du site de lecture dans `Paramètres`.

### 0.1.9.0 — Jalon 1 · Stabilisation
- Correction du formatage `rustfmt` dans `src-tauri/src/lib.rs` (cause de l'échec CI sur `cargo fmt --check`).
- Réconciliation documentaire : doublon `D15` renuméroté en `D19` (suspendue), ajout de `D20` (`1A, 2A, 3B`), création de `docs/ROADMAP.md` (7 jalons + liste de gel + inventaire des voies de lecture), et ajout de la règle de test bout-en-bout dans `docs/REGLES.md`.
- Ajout d'un test de régression documentant et vérifiant le défaut de priorité de la file d'attente dans `ui/app.js` (`handleManualNext`) jusqu'au refactor du Jalon 4.

- Pont de session YouTube Music en coulisses (`src-tauri/src/ytm.rs`, `src-tauri/src/ytm_session.rs`, D19) : le client web officiel `music.youtube.com` tourne dans une WebView dédiée (`ytm-player`) et masquée avec le compte de l’utilisateur (Premium pris en charge, sans pub ni arrêt à la réduction), piloté par les contrôles unifiés de RMusic (`play/pause`, `précédent/suivant`, `seek`, `volume/sourdine`, pochette `data:` URI, lecture en arrière-plan). Navigation fermée aux hôtes Google/YouTube officiels, aucun accès IPC distant, aucune lecture de cookies ni stockage. Nouvelles commandes fermées `ytm_open_login`, `ytm_hide_window`, `ytm_status`, bouton « Session YouTube Music » et manifeste MSIX `0.1.4.0`.
- Architecture multisource (`src-tauri/src/provider.rs`) et moteur audio local pur Rust (`src-tauri/src/audio_engine.rs`, `local_library.rs`, `lyrics.rs`, `local_commands.rs`, `platform/windows/media_controls.rs`) : lecture MP3, FLAC, M4A/ALAC, AAC, WAV, OGG/Vorbis et Opus (`symphonia 0.6.1` + `symphonia-opus`), import fichiers/dossiers, métadonnées et pochettes validées par octets magiques (`lofty`), persistance atomique avec `trackRef` opaques, recherche titre/artiste/album, historique, reprise après redémarrage, aléatoire/répétition, lecture en arrière-plan, commandes multimédias Windows 11 (SMTC), paroles synchronisées LRC style Apple Music dans la vue Écoute et manifeste MSIX `0.1.3.0`.
- Refonte visuelle « RMusic Audio » sombre bordeaux & verre fumé (`ui/studio.html`, `ui/styles.css`, `ui/app.js`) : fond atmosphérique diagonal en CSS pur, panneaux en verre fumé, logo R en ruban corail SVG local, scène typographique sans surface vidéo (`#player-embed-mount` conservé inactif), mini-lecteur flottant, vue Écoute intégrée (`Bibliothèque ↔ Écoute` avec `Échap`), aperçus « À suivre », compact `800×600` où la file remplace les playlists à gauche, et contrôles de transport honnêtement désactivés en l’absence de source audio-only autorisée.
- Refonte visuelle « Liquid Glass » de l’interface Studio (`ui/studio.html`, `ui/styles.css`, `ui/app.js`) : architecture CSS en 9 `@layer`, barres et en-têtes en verre givré sans double superposition, scène cerise `#player-slot`, grille réactive bureau/compact, contrastes WCAG 2.2 AA et modes `prefers-reduced-motion`, `prefers-reduced-transparency` et `forced-colors`, sous CSP stricte inchangée.
- Lecteur officiel intégré dans `#player-slot` sous Windows (`SetParent` + `WS_CHILD`, commande `resize_player` fermée sur la seule capacité `studio`, bornes validées et confinées à la zone cliente, confinement `Fetch` `Referer` et absence de capability préservés), vignettes fetched côté Rust sans identifiant ni redirection (hôtes Google/YouTube autorisés, magic bytes JPEG/PNG/WebP, cache borné à 250 entrées purgé à la déconnexion, `data:` URI uniquement sous `img-src 'self' data:`), décodage des entités HTML dans les titres YouTube et manifeste MSIX de recette `0.1.1.0`.
- Ajout du transport HTTPS Rust pour les trois lectures YouTube Data API, avec refus des redirections et réponses bornées.
- Branchement des commandes Studio sur OAuth Desktop et le transport HTTPS sous Windows. Connexion et requêtes sur des threads de travail, annulation depuis Studio, jeton en mémoire Rust et rejet des résultats d’une session invalidée. Le lancement du Studio intégré et la recette Google restent à valider.
- Activation de la fenêtre locale Studio (`ui/studio.html`, capacité `studio` fermée, CSP `frame-src 'none'`, liste blanche de navigation exacte) et intégration de la vue lecteur officielle isolée (`player`, sans capability, identité MSIX requise, confinement `Fetch` `Referer`, fermeture sur réduction/fermeture/déconnexion). Recette Windows MSIX et consentement Google en attente.

- Ajout du banc de lecture Windows T04 avec saisie locale d’une référence publique, interception WebView2 CDP `Fetch` (`Request` + `Response`) garantissant le `Referer` exact et bloquant les redirections `301/302/303/307/308`.
- Clôture de l’étude de faisabilité J1 (T05, décision D18) : favorable sur Windows, en attente de confirmation finale pour ouvrir J2.
- Ajout du module OAuth Desktop en mémoire uniquement (`src-tauri/src/auth.rs`, T06) avec PKCE S256, `state` aléatoire, portée `youtube.readonly` stricte et serveur de retour loopback éphémère.
- Ajout de l’interface studio originale (`ui/studio.html`, `ui/styles.css`, `ui/app.js`, `ui/tests/layout.html`, T07) avec données fictives, navigation clavier et états normal/vide/erreur (`ui/index.html` conservé pour le banc T04).
- Ajout du client API YouTube Data v3 en mémoire (`src-tauri/src/api.rs`, `src-tauri/tests/api.rs`, T08) limité aux trois méthodes de D13 avec références/curseurs opaques et erreurs fermées.
- Ajout du module de file de séance en mémoire (`ui/queue.js`, `ui/tests/queue.html`, T09) préservant les doublons et l’immutabilité des sources.
- Ajout des sept commandes studio fermées et des capacités/permissions isolées (`src-tauri/src/commands.rs`, `src-tauri/capabilities/studio.json`, `src-tauri/permissions/studio.toml`, `src-tauri/tests/ipc.rs`, T10) clôturant J2.
- Câblage des sept commandes `#[tauri::command]` dans `src-tauri/src/lib.rs`, client IPC fermé (`ui/client.js`), contrôleur asynchrone recherche/compte (`ui/app.js`, `ui/studio.html`) rejetant les réponses tardives et tests hors ligne (`ui/tests/search.html`, `ui/tests/search.test.js`, T11).
- Ajout du contrôleur de playlists paginées (`ui/playlists.js`), du helper `findNextEntry` (`ui/queue.js`), de leur intégration dans `ui/app.js` (préparation de file, pistes indisponibles signalées, passage manuel, purge complète sur déconnexion/`signed_out`) et des tests hors ligne (`ui/tests/playlists.html`, `ui/tests/playlists.test.js`, T12).
- Ajout des contrôles de recette hors ligne (`src-tauri/tests/player.rs`) et de la grille de recette produit dans `docs/ESSAI.md` (T13).
- Préparation de diffusion (`docs/confidentialite.md`, mise à jour de `README.md`, `SECURITY.md` et `.github/workflows/ci.yml` avec tests UI hors ligne sur 3 OS, T14) clôturant J3. Publication suspendue jusqu’aux validations Google Cloud et recette humaine finale.

- Ajout du banc MSIX qui vérifie l’identité effective d’un processus Windows avant l’essai du lecteur.
- Ajout du prototype Tauri sous Windows et du banc WebView2 qui vérifie le refus des redirections principales.
- Création du plan de faisabilité Windows, des décisions d’architecture et de la fiche de test.
- Ajout des règles de contribution, des modèles GitHub et de la vérification sur trois systèmes.

Aucune version de l’application n’a été publiée.
