# Studio — refonte 0.5.0 (sur base 0.4.7 / `24cd732`)

## Ce que la refonte 0.5.0 change

1. **Direction artistique & mise en page (`ui/studio.css`, `ui/home.js`)**
   - Thème sombre obsidienne (`#101012`) avec accent corail/poppy (`#ff657b`) cohérent avec le logo RMusic.
   - Bannière d’accueil illustrée en CSS pur (disque vinyle, zéro ressource externe). Compactée automatiquement dès que la bibliothèque contient des éléments, avec la carte de reprise intégrée.
   - Raccourcis directs dans le rail gauche : **Favoris**, **Mes playlists**, **Historique**. Playlists YouTube séparées dans leur propre section.
   - File d’attente repliée par défaut et ouvrable à la demande. Mini-lecteur pleine largeur en bas de la fenêtre.
   - Carrousels horizontaux avec flèches `‹` / `›` affichées uniquement en cas de débordement (`ResizeObserver`). Rangée d’artistes circulaire.

2. **Modules extraits de `ui/app.js`**
   - `ui/dom.js` : utilitaires DOM purs, garde `data:` URI image, cartes d’état/erreur, dates relatives.
   - `ui/history-nav.js` : pile d’historique de navigation interne (`canBack`, `canForward`, `push`, `back`, `forward`) conservant la vue, le filtre et le `scrollTop` sans réaffecter `Alt+flèches`.
   - `ui/home.js` : bannière d’accueil et contrôles des carrousels.
   - `ui/library.js` : favoris, historique, liste des playlists personnelles et **page playlist dédiée** (pochette, compteur, Tout lire, Aléatoire, filtre instantané, tri).
   - `ui/artist.js` : fiche artiste enrichie (portrait vérifié TheAudioDB vs monogramme, puces genre/style/pays/année, biographie `<details>` repliable et section **Dans votre bibliothèque**).
   - `ui/settings.js` : statuts distincts catalogue OAuth / session du site, fiche des raccourcis clavier réels (`<kbd>`) et note de confidentialité.

3. **Tests & CI**
   - Nouveau test unitaire `ui/tests/history-nav.test.js` ajouté à `.github/workflows/ci.yml`.
   - `ui/tests/layout.html` adapté à la barre pleine largeur et à la file repliée par défaut (`800×600` et `1440×900`).
   - CSP stricte vérifiée (`style-src 'self'`, aucun `<style>`, aucun `style=""`, aucune URL externe).

## Points restants (hors périmètre 0.5.0 / à traiter ensuite)

| Domaine | Constat | Prochaine étape |
|---|---|---|
| Résolution par identité persistante | `src-tauri/src/commands.rs` résout encore les `trackRef` temporaires dans le catalogue actif. | P0 : résolution côté Rust par `trackId` stable après relance, sans jamais stocker de jeton sur disque. |
| Diffusion YouTube | `src-tauri/src/ytm_session.rs` conserve une WebView masquée. | Valider un mécanisme officiel visible conforme aux conditions du fournisseur avant distribution publique. |
| Maintenance `ui/app.js` | Environ 3 000 lignes restantes (recherche, lecteur, paroles, file, menu contextuel, raccourcis). | Poursuivre l’extraction (`search.js`, `queue-panel.js`, `context-menu.js`, `transport.js`) et consolider `studio.css` dans `styles.css`. |
| Pages albums | Pas encore de vue album dédiée (dépendant de données album fiables). | Enrichir via source autorisée vérifiée avant d’exposer des pages albums. |
| Vérification visuelle réelle | `ui/studio.html` vérifié statiquement et via tests JS hors ligne. | Contrôle interactif complet avec un compte Google réel et les tailles `800×600` / `1440×900` / zoom `200 %`. |
