---
name: webview-bridge
description: Script injecté dans music.youtube.com et communication avec Rust. À utiliser pour lire le morceau en cours ou piloter la lecture.
---

- La page distante est non fiable : valide type, taille et URL de chaque message côté Rust.
- Préfère l'API Media Session du navigateur aux sélecteurs CSS.
- Regroupe les sélecteurs indispensables dans un seul fichier ; en cas d'échec, le lecteur continue sans la fonction.
- N'expose aucune commande générique (fichiers, shell, ouverture d'URL libre).
- Aucun accès aux cookies.
