# Politique de confidentialité · RMusic

**État** : brouillon pré-diffusion (aucune version publique publiée). RMusic est un lecteur de bureau **non officiel** et indépendant de Google et de YouTube.

## 1. Données traitées

Lorsque l’utilisateur autorise explicitement la connexion OAuth Google (à venir après configuration d’un projet Google Cloud vérifié), RMusic demande **une seule portée** :

- `https://www.googleapis.com/auth/youtube.readonly`

Cette autorisation sert uniquement à exécuter les trois lectures officielles prévues par YouTube Data API v3 (`search.list`, `playlists.list`, `playlistItems.list`).

## 2. Stockage et durée de conservation

- **Jeton d’accès OAuth** : conservé **exclusivement en mémoire vive du processus Rust**. Aucune écriture sur disque, aucun trousseau système, aucun journal, aucun passage à la WebView ni via IPC.
- **Accès hors ligne et renouvellement** : jamais demandés. Tout jeton de renouvellement éventuellement reçu est ignoré et jamais conservé.
- **Résultats, playlists et file de séance** : conservés **uniquement en mémoire** pour la durée de la session.
- **Cookies et jetons de navigation** : RMusic ne lit ni ne copie aucun cookie ni jeton du site, du navigateur ou de la WebView.
- **Télémétrie et suivi** : aucun serveur RMusic tiers, aucune publicité ajoutée, aucun outil d’analyse ou de télémétrie.

## 3. Purge et déconnexion

À la déconnexion, à l’expiration du jeton, au changement de compte ou à la fermeture de l’application :
- Le jeton d’accès en mémoire est effacé immédiatement.
- Les playlists, pistes, curseurs opaques et la file de séance sont purgés.
- Le lecteur intégré est détruit.

Toute nouvelle session exige un nouveau consentement dans le navigateur système.

## 4. Révocation de l’accès Google

L’utilisateur peut révoquer l’autorisation accordée à RMusic à tout moment depuis les paramètres de son compte Google :

- <https://myaccount.google.com/permissions>

## 5. Lecteur officiel et conditions tierces

La lecture s’effectue exclusivement dans le lecteur YouTube officiel (`/embed/`) visible, sans blocage de publicités, sans téléchargement, sans extraction de flux ni contournement de DRM ou de Premium. L’usage du service reste soumis aux conditions d’utilisation de YouTube (<https://www.youtube.com/t/terms>) et aux règles de confidentialité de Google (<https://policies.google.com/privacy>).

## 6. Quotas et diffusion

Avant toute diffusion publique :
- Les quotas du projet Google Cloud et la procédure de vérification OAuth doivent être validés.
- Le binaire distribué ne doit contenir aucun secret client ni clé API partagée.
- La recette humaine finale ([ESSAI.md](ESSAI.md#t13--grille-de-recette-produit-hors-ligne-et-manuelle)) doit être complétée.
