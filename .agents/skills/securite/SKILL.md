---
name: securite
description: Revue de sécurité. À utiliser pour toute modification d'IPC, capabilities, CSP, navigation, mise à jour ou dépendance.
---

- Liste blanche des domaines de navigation ; les autres liens s'ouvrent dans le navigateur.
- Vérifie les capabilities : rien de large pour une origine distante.
- cargo audit et cargo deny (vulnérabilités, licences).
- Aucun secret dans le dépôt ni dans les logs.
