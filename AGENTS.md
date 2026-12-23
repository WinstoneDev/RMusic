# Règles du projet
Lecteur de bureau open source et NON OFFICIEL pour YouTube Music. Rust + Tauri 2. Windows d'abord, macOS et Linux ensuite.

## Sources de vérité
docs/PLAN.md (architecture, tâches), docs/DECISIONS.md (choix et raisons). Lis-les avant de coder.

## Interdits
- Pas de blocage de publicités, de téléchargement, d'extraction de flux ni de contournement de DRM ou de Premium.
- Ne jamais lire, stocker ou journaliser cookies et jetons Google.
- La page distante n'a jamais accès à des commandes Tauri au-delà de la liste définie dans PLAN.md.
- Pas de logo ni de marque YouTube dans le nom ou l'icône.

## Méthode
- Une tâche = une branche = une petite PR, avec ses tests.
- Code spécifique à un OS isolé dans src-tauri/src/platform/.
- Avant de dire « terminé » : cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test. Montre la sortie.
- Si une information manque ou qu'une API est incertaine, vérifie la documentation ; n'invente pas.

## Sous-agents
Utilise-les quand les tâches sont indépendantes (3 en parallèle maximum) : explorer (lecture), dev (code), reviewer (relecture avant chaque PR). Deux agents n'écrivent jamais dans les mêmes fichiers.
