---
name: studio-css
description: Tokens CSS, mise en page et responsive du Studio. À utiliser pour toute modification de ui/styles.css ou de la mise en page.
---

- Tokens en variables CSS (`:root`), organisés avec `@layer`, CSS Grid et container queries lorsque pertinent.
- Aucune balise `<style>` ni attribut `style=""`, y compris via `innerHTML` (bloqués par la CSP `style-src 'self'`).
- Valider le rendu et les débordements à `800×600` (file repliée), `1440×900` et au zoom `200 %`.
- Respecter `prefers-reduced-motion` et `forced-colors` (contraste lisible en mode contraste élevé Windows).
- Vérifier le support WebKit avant d'utiliser une fonctionnalité CSS récente (compatibilité macOS et Linux future).
