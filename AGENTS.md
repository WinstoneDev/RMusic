# Règles du projet
Lecteur de bureau open source et NON OFFICIEL pour YouTube Music. Rust + Tauri 2. Windows d'abord, macOS et Linux ensuite.

## Sources de vérité
docs/PLAN.md (architecture, tâches), docs/DECISIONS.md (choix et raisons). Lis-les avant de coder.

## Interdits
- Pas de blocage de publicités, de téléchargement, d'extraction de flux ni de contournement de DRM ou de Premium.
- Ne jamais accéder aux cookies ou jetons du site, du navigateur ou de la WebView. Seule exception pour les jetons Google applicatifs ci-dessous.
- La page distante n'a jamais accès à des commandes Tauri au-delà de la liste définie dans PLAN.md.
- Pas de logo ni de marque YouTube dans le nom ou l'icône.

## OAuth Google · Accord du responsable (D14)
- Après validation de J1, seul le client Rust de RMusic peut utiliser un jeton d’accès OAuth émis pour RMusic après consentement dans le navigateur système. Seule portée autorisée : `https://www.googleapis.com/auth/youtube.readonly`. Uniquement pour les lectures YouTube Data API prévues au plan.
- Mémoire du processus Rust uniquement. Aucun stockage sur disque ou dans un coffre, aucun journal, IPC, passage à la WebView ou aux diagnostics. Ne demander ni accès hors ligne ni renouvellement. Ignorer sans conserver tout jeton de renouvellement reçu.
- Abandonner le jeton à la déconnexion, à l’expiration, au changement de compte ou à la fermeture. Toute nouvelle session exige une nouvelle autorisation. Voir [D14](docs/DECISIONS.md#d14).

## Interface Studio (`ui/`)
- Ne jamais assouplir la CSP de `src-tauri/tauri.conf.json` (pas de `<style>`, `style=""` ni ressources distantes).
- Aucun secret, jeton ni URL brute en JS.
- Aucune dépendance d'exécution sans accord explicite du responsable.
- Appliquer `securite` pour tout changement touchant l'IPC, la navigation ou la CSP, et `qualite-pr` à la fin de chaque tâche.

## Méthode
- Une tâche = une branche = une petite PR, avec ses tests.
- Code spécifique à un OS isolé dans src-tauri/src/platform/.
- Avant de dire « terminé » : cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test. Montre la sortie.
- Si une information manque ou qu'une API est incertaine, vérifie la documentation ; n'invente pas.

## Sous-agents
Utilise-les quand les tâches sont indépendantes (3 en parallèle maximum) : explorer (lecture), dev (code), reviewer (relecture avant chaque PR). Deux agents n'écrivent jamais dans les mêmes fichiers.
