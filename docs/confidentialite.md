# Politique de confidentialité · RMusic

**État** : brouillon pré-diffusion (aucune version publique publiée). RMusic est un lecteur de bureau **non officiel** et indépendant de Google et de YouTube.

## 1. Aucun compte

RMusic ne demande aucun compte et n’utilise ni l’API Google, ni OAuth, ni clé, cookie ou jeton Google ([D25](DECISIONS.md#d25)).

## 2. Recherche et tendances

Le texte recherché et l’adresse IP sont transmis à `music.youtube.com`. Les pochettes sont chargées depuis les serveurs d’images de YouTube et de Google. L’Accueil demande les tendances françaises à son ouverture.

## 3. Données gardées sur l’ordinateur

- Favoris, playlists RMusic, historique d’écoute, file et dernier titre : enregistrés localement, jamais envoyés à un serveur RMusic.
- Résultats de recherche : en mémoire, effacés à la fermeture.
- Aucune publicité ajoutée, aucun outil d’analyse ou de télémétrie.

## 4. Anciennes versions

Les versions précédentes pouvaient enregistrer une autorisation Google dans le Gestionnaire d’identifiants Windows. RMusic l’efface au démarrage. L’accès accordé peut aussi être retiré depuis <https://myaccount.google.com/permissions>.

## 5. Lecture et conditions tierces

RMusic lit directement les flux audio publics de YouTube ([D24](DECISIONS.md#d24)). Pour chaque titre, l’application contacte `www.youtube.com` et `*.googlevideo.com`, qui reçoivent l’adresse IP et l’identifiant du titre, sans compte, cookie ni jeton Google. Un identifiant de visite anonyme remis par YouTube est gardé en mémoire jusqu’à la fermeture. Aucun flux n’est enregistré sur disque et aucun DRM ni accès Premium n’est contourné.

Cet usage n’est pas officiel et n’est pas autorisé par les conditions d’utilisation de YouTube (<https://www.youtube.com/t/terms>). Voir aussi les règles de confidentialité de Google (<https://policies.google.com/privacy>).

## 6. Diffusion

Avant toute diffusion publique :
- Le binaire distribué ne doit contenir aucun secret.
- La recette humaine finale ([ESSAI.md](ESSAI.md#t13--grille-de-recette-produit-hors-ligne-et-manuelle)) doit être complétée.
