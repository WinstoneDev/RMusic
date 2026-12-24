# Feuille de route RMusic

Source de vérité produit et exécution, mise à jour après le commit `58a5336` sur `rmusic-0.5.0-studio` (cahier des charges `RMusic-Gemini.zip`).

## Règle de validation
Un jalon ou une version ne peut être déclaré terminé que si **toutes** ses fonctionnalités sont accessibles depuis l’interface utilisateur, raccordées au backend, testées dans leur parcours réel et conformes aux critères d’acceptation. Un module inutilisé, une fonction isolée ou une interface sans comportement opérationnel ne compte pas comme livré.

## Cap produit
RMusic est une application musicale desktop centrée sur la découverte, la bibliothèque personnelle et l’organisation de l’écoute, avec une intégration YouTube conforme aux règles applicables.

> [!NOTE]
> Depuis `232f378` (fusionné sur `main`), `src-tauri/src/commands.rs::select` appelle directement la surface officielle visible `player::open_studio_player` et met en pause toute session `ytm_session` héritée. Le préchauffage `ytm_session::prewarm` au démarrage a été retiré. La recette MSIX réelle (`D18`/`D22`) reste requise avant toute distribution publique.

## État honnête après `58a5336`
| Lot | Statut | Vérifié | Reste à faire / bloqué |
| --- | --- | --- | --- |
| Transversal (D21 / conformité) | Partiel | `youtube.readonly` strict par défaut, `/videos/rate` bloqué sur le transport GET, D21 documentée | Remplacer `ytm_session` masqué avant diffusion publique |
| `0.5.1` Crédits & `- Topic` | Raccordé | Tests JS `artist_credits.test.js` OK, affiché sur toutes les vues + boutons `feat.` cliquables | Lancer `cargo test` (MSVC requis), recette compte réel |
| `0.5.2` Note YouTube | Lecture seule | `track_rating` IPC + `#transport-yt-like` (`can_write: false`) + test client OK | Écriture `videos.rate` soumise à accord explicite `youtube.force-ssl` (D21) |
| `0.5.3` / `0.6.0` Accueil YouTube | Raccordé | `liked_videos`, `subscriptions`, `music_trends` auto-chargés avec purge, erreurs par rayon et pagination « Charger plus » (`R21`) | Recette sur compte réel |
| `0.6.1` / `0.6.2` Artistes & albums | Raccordé (partiel) | Fiche artiste TheAudioDB (`ui/artist.js`) + vue album dédiée (`ui/album.js`) raccordée + `album.test.js` | MusicBrainz / Cover Art Archive |
| `0.7.0` Paroles LRC / TTML | Raccordé (import local) | `lyrics_parser.test.js` OK, import `.lrc`/`.ttml`/`.xml`/`.txt` câblé dans `#listening-lyrics-panel` | Test visuel sur lecture réelle, retour au direct après défilement manuel |
| `0.8.0` Préférences indépendantes | Raccordé (saisie) | `recommendations.test.js` OK, carte préférences + reset dans `ui/settings.js` | Rayon de recommandations sur un catalogue indépendant autorisé |
| `1.0.0` Livraison | Non démarré | CI JS (11 suites) + `cargo clippy` + `cargo fmt` OK | `cargo test` MSVC, vérification OAuth Google, packaging signé Windows |
| Acquis réel | Non livré / partiel |
| --- | --- |
| Démarrage sur `Accueil`, retrait de la musique locale de la navigation principale | Enchaînement automatique de la file RMusic (`ended`) absent |
| Chargement automatique des playlists (actuellement déclenché dans `renderAll`) | Véritable `PlaybackController` centralisé absent |
| Distinction des états OAuth API / session du site | Conflit d’état du bouton Suivant (`transportNext` / `queueNextAction`) |
| Priorité de la file RMusic sur le clic manuel **Suivant** + test `queue-priority.test.js` | `queue-priority.test.js` absent de `ci.yml` |
| Retrait du réglage trompeur de qualité audio (`tiny/medium/large/hd720`) | `metadata.rs` (TheAudioDB) non raccordé (aucun IPC, aucune page artiste/album) |
| Formatage Rust (`cargo fmt --check`) | Accueil encore dépendant de `localHistory` et « Reprendre l’écoute » ne relance rien |
| | `ui/app.js` toujours monolithique (> 2 300 lignes) |
| | Reconnexion OAuth au redémarrage inchangée (contrainte mémoire `D14`) |

## Plan d’exécution en trois versions

### Version `0.3.1` — Lecture et file d’attente (en cours)
- Contrôleur de lecture unique (côté UI et état de file cohérent, `handleManualNext` / `handleManualPrev` / suppression du conflit `transportNext` vs `queueNextAction`).
- Enchaînement naturel automatique sur fin de piste confirmée (`ended`), protégé contre les changements rapides (génération / séquence).
- Actions de file : **Lire ensuite**, **Ajouter à la fin**, suppression, réordonnancement, aléatoire, répétition.
- Synchronisation de la file et du mini-lecteur.
- Déplacement du chargement auto des playlists hors de `renderAll()`.
- Ajout de `queue-priority.test.js` dans `.github/workflows/ci.yml`.
- Tests de régression automatisés couvrant clic manuel, fin naturelle, échec de sélection et changements rapides.

### Version `0.3.2` — Bibliothèque musicale (à venir)
- Historique RMusic indépendant du moteur audio local.
- Favoris propres à l’application.
- Playlists personnelles RMusic.
- Reprise réelle d’une sélection (pas un simple `setView("listening")`).
- Menu contextuel sur chaque morceau.
- Découpage progressif de `ui/app.js` (`playback.js`, `home.js`, `settings.js`, `history.js`, etc.).
- Amélioration du parcours de reconnexion dans les limites de `D14`.

### Version `0.4.0` — Découverte musicale (à venir)
- Raccordement effectif de `metadata.rs` (TheAudioDB) via IPC + permissions + cache.
- Pages artistes et pages albums.
- Illustrations HD autorisées (CSP inchangée, `data:` URI validées).
- Artistes similaires et sélections personnalisées RMusic.
- Accueil véritablement dynamique.

## Fonctionnalités gelées / suspendues
- **WebView YouTube Music masquée (`D19`)** : développement suspendu pour toute évolution de contournement ; la distribution publique reste bloquée tant qu’une voie conforme n’est pas validée.
- **Moteur audio local & paroles LRC** : conservés dans Git, retirés de l’UI principale.
- **Évolution OAuth au redémarrage (`D14`)** : jeton en mémoire uniquement.
- **Égaliseur, fondu, visualiseur, Discord, thèmes, IA, releases macOS/Linux** : reportés (CI maintenue sur 3 OS).
