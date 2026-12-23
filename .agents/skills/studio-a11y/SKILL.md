---
name: studio-a11y
description: Accessibilité clavier et lecteur d'écran (WCAG 2.2 AA). À utiliser pour tout élément interactif, rendu dynamique ou raccourci clavier dans ui/.
license: MIT — voir LICENSE (adapté de addyosmani/agent-skills accessibility-engineering @ c97645dcad28174d8844da0b6a6df6a891afa6fc)
---

# Accessibilité du Studio (WCAG 2.2 AA)

Adapté de `accessibility-engineering` (`addyosmani/agent-skills`, commit `c97645dcad28174d8844da0b6a6df6a891afa6fc`), sans serveur local ni commandes `npx` en ligne.

## Règle de base

**HTML natif avant ARIA.** Utiliser `<button>`, `<input>`, `<label>`, `<nav>`, `<main>`, `<ul>`/`<li>`, `<fieldset>` avant d’ajouter du ARIA. Ne jamais ajouter un raccourci clavier qui entre en conflit avec `media-controls` ou la navigation native.

## Tri des anomalies (gravité)

- **Critique** : bloque l’accès au lecteur d’écran (bouton sans nom accessible, piège clavier).
- **Sérieuse** : rend l’usage très difficile (contraste insuffisant, champ sans étiquette, focus invisible).
- **Modérée** : crée de la confusion (saut de niveaux de titres, ARIA redondant).
- **Mineure** : amélioration progressive (`lang` sur un fragment d’une autre langue).

## Vérification manuelle (obligatoire)

Les outils automatisés (`axe-core` lorsqu’il est installé en dev) ne sont qu’un test de fumée, jamais une preuve de conformité.

### Clavier
1. Parcourir chaque élément interactif avec `Tab` / `Maj+Tab` — focus visible sur tous les fonds.
2. Activer boutons et actions avec `Entrée` / `Espace`.
3. Naviguer dans la bibliothèque, les résultats et la file de séance (flèches / tabulation cohérente).
4. **Restaurer le focus** après un nouveau rendu dynamique ou la fermeture d’un panneau.
5. Vérifier l’absence de piège clavier.

### Lecteurs d’écran (NVDA et Narrateur Windows)
1. Structure des titres et repères (`main`, `nav`, régions nommées) logique.
2. Formulaires et boutons clairement annoncés (libellés explicites, messages d’erreur associés).
3. Mises à jour asynchrones annoncées via **`aria-live`** (`polite` pour résultats/états, `assertive` pour erreurs bloquantes) sans spam.

### Visuel
1. Contraste : `4.5:1` texte courant, `3:1` grand texte et composants UI.
2. Zoom `200 %` : aucune perte de contenu ni chevauchement.
3. Mode contraste élevé Windows (`forced-colors`) et `prefers-reduced-motion` respectés.
4. Cibles interactives conformes à WCAG 2.2 SC 2.5.8 (`24×24` px CSS minimum ou espacement équivalent).

## Signaux d’alerte

- Élément cliquable (`<div>`, `<span>`) non focalisable au clavier.
- Couleur utilisée seule pour indiquer un état (erreur, piste indisponible, sélection).
- `outline: none` sans remplacement visible.
- `aria-label` utilisé à la place d’un vrai HTML sémantique.
- État vide, chargement ou erreur non annoncé aux lecteurs d’écran.

## Liste de contrôle avant livraison

- [ ] HTML natif en priorité, ordre de focus conforme à l’ordre visuel.
- [ ] Navigation clavier complète dans bibliothèque, résultats et file, focus restauré après rendu dynamique.
- [ ] `aria-live` opérationnel pour les résultats et erreurs.
- [ ] Contrastes, zoom `200 %`, `forced-colors`, `prefers-reduced-motion` et SC 2.5.8 vérifiés.
- [ ] Contrôle manuel NVDA / Narrateur Windows effectué (ou explicitement noté `non testé`).
