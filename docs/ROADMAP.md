# Feuille de route RMusic

Source de vérité produit et exécution, mise à jour après l’audit de `0.3.0.0` (`1cda7aa`).

## Règle de validation
Un jalon ou une version ne peut être déclaré terminé que si **toutes** ses fonctionnalités sont accessibles depuis l’interface utilisateur, raccordées au backend, testées dans leur parcours réel et conformes aux critères d’acceptation. Un module inutilisé, une fonction isolée ou une interface sans comportement opérationnel ne compte pas comme livré.

## Cap produit
RMusic est une application musicale desktop centrée sur la découverte, la bibliothèque personnelle et l’organisation de l’écoute, avec une intégration YouTube conforme aux règles applicables.

> [!NOTE]
> Le chemin de lecture actuel en production (`src-tauri/src/commands.rs` → `src-tauri/src/ytm_session.rs`) utilise encore la WebView `ytm-player` masquée héritée de `D19`. Tant qu’un mécanisme de lecture autorisé et conforme n’est pas validé et branché, la distribution publique reste bloquée.

## Bilan honnête de `0.3.0.0` (`1cda7aa`)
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
