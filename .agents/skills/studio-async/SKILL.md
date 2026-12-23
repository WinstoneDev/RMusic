---
name: studio-async
description: État, courses asynchrones et appels IPC du Studio. À utiliser pour toute modification de ui/app.js, ui/client.js, ui/playlists.js ou ui/queue.js.
---

- Modules ES avec un propriétaire d'état unique ; séparer strictement le rendu des appels IPC.
- Passer uniquement par `ui/client.js` pour invoquer les commandes Tauri ; n'ajouter aucune commande sans décision dans `docs/PLAN.md`.
- Numéro de requête / génération pour ignorer toute réponse périmée ou arrivée dans le désordre.
- Invalidation globale immédiate à `disconnect` et `signed_out` (purge résultats, playlists, pistes, file et sélection).
- Piège principal : un `AbortController` n'interrompt pas un `invoke` Tauri déjà parti, il permet seulement d'ignorer le résultat. Pour `select` (qui a un effet de bord), sérialiser les appels ou gérer l'ordre côté Rust.
- Rendre toutes les données dynamiques avec `textContent` (jamais `innerHTML` avec des données non fiables).
- Ne jamais journaliser de réponse brute, identifiant vidéo, titre ou jeton.
