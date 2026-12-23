---
name: studio-design
description: Direction visuelle et états du Studio RMusic. À utiliser pour tout nouvel écran ou composant, refonte visuelle ou texte d'état (vide, chargement, erreur).
license: Apache-2.0 — voir LICENSE.txt (adapté de anthropics/skills frontend-design @ 41bbe19d1a1a7eaab5e7bb9050a417e5c6cffc8f)
---

# Direction visuelle du Studio RMusic

Adapté de `frontend-design` (`anthropics/skills`, commit `41bbe19d1a1a7eaab5e7bb9050a417e5c6cffc8f`). Remplace la logique « page web » (hero marketing, effets d’accroche) par celle d’un outil desktop audio natif, sobre et lisible.

## Ancrage produit et contraintes strictes

- **Hiérarchie desktop dense** : bibliothèque / playlists, résultats de recherche, file de séance — chaque zone a un rôle clair et un rythme compact adapté aux tailles `800×600` et `1440×900`.
- **Polices locales uniquement** : aucun chargement de police distante. Jouer sur les graisses, tailles et espacements système avec une échelle typographique nette.
- **Aucune imitation de YouTube** : ni logo, ni marque, ni reprise de la charte visuelle YouTube.
- **Rendu soigné sans pochettes distantes** : `img-src 'self' data:` bloque les images externes. Concevoir des lignes de pistes et des états lisibles sans image distante (alignement, hiérarchie titre/chaîne, indicateurs typographiques sobres).
- **Contrôles honnêtes uniquement** : ne dessiner aucun contrôle qu’aucune des 7 commandes `studio` ne permet d’honorer (pas de lecture, pause, barre de progression ni volume dans le Studio — ces contrôles restent dans le lecteur officiel isolé).

## Principes typographiques et structurels

- Une ou deux familles système distinctes au maximum ; longueur de ligne `< 80` caractères pour les textes courants.
- Éviter les tics de page générée :
  - un seul mot mis en valeur arbitrairement dans un titre ;
  - des étiquettes en MAJUSCULES systématiques (`eyebrow` au-dessus de chaque bloc) ;
  - des numéros `01 / 02 / 03` sur des contenus non séquentiels ;
  - des cartes SaaS identiques avec la même ombre douce et des dégradés décoratifs ;
  - des séparateurs `·` ou `—` et flèches `→` ajoutés mécaniquement ;
  - un fond crème chaud + terracotta ou un noir acide générique non justifié par le brief.
- La structure visuelle (bordures, séparateurs, alignements, espaces) doit encoder une information utile, pas décorer.
- Animations discrètes et déclenchées uniquement par l’action utilisateur (ouverture, repli, confirmation), en respectant `prefers-reduced-motion`.

## Processus en deux passes

1. **Plan court** avant de coder :
   - Palette compacte (4 à 6 variables nommées, contrastes vérifiés).
   - Rôles typographiques système.
   - Schéma de mise en page (prose courte ou wireframe ASCII) et alignement.
2. **Critique contre le brief** : retirer tout choix qui ressemble à un gabarit générique ou à un ornement inutile avant d’écrire le code.

## Écriture et états de l’interface

Couvrir explicitement les 4 états : **déconnecté**, **vide**, **chargement**, **erreur**.

- Écrire du point de vue de l’utilisateur, voix active, sans jargon interne ni code opaque.
- Conserver le même libellé d’action tout au long du flux.
- Les erreurs disent ce qui s’est passé et comment corriger (sans s’excuser, sans afficher de réponse brute, URL ou secret).
- Un écran vide invite concrètement à agir (ex. lancer une recherche ou se connecter).
