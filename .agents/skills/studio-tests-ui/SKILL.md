---
name: studio-tests-ui
description: Tests UI hors ligne, CSP et vérifications visuelles. À utiliser avant de livrer tout changement dans ui/.
license: Apache-2.0 — voir LICENSE.txt (inspiré de anthropics/skills webapp-testing @ b9e19e6f44773509fbdd7001d77ff41a49a486c1)
---

# Tests UI hors ligne et visuels du Studio

Inspiré de `webapp-testing` (`anthropics/skills`, commit `b9e19e6f44773509fbdd7001d77ff41a49a486c1`), transposé de Python vers **Node** pour RMusic et durci autour de la CSP locale.

## Tests Node existants (obligatoires)

Toujours conserver et exécuter les tests ES modules hors ligne :

```powershell
node --input-type=module -e "import { runSearchTests } from './ui/tests/search.test.js'; import { runPlaylistsTests } from './ui/tests/playlists.test.js'; await runSearchTests(); await runPlaylistsTests(); console.log('UI_TESTS_OK');"
```

## Playwright en dépendance de développement (après accord)

Lorsque Playwright (et optionnellement `axe-core`) est ajouté en `devDependency` :

- **Serveur local éphémère** : servir `ui/` en local avec la **vraie CSP** extraite de `src-tauri/tauri.conf.json` (en-tête HTTP `Content-Security-Policy`). Fermer proprement le serveur et le navigateur à la fin du test.
- **Zéro réseau externe** : intercepter/bloquer toute requête sortante hors `localhost`/`127.0.0.1` et échouer si une ressource distante est tentée.
- **IPC simulé** : simuler uniquement les 7 commandes `studio` (`connect`, `disconnect`, `search`, `playlists`, `tracks`, `select`, `close_player`).
- **Zéro violation tolérée** : échouer sur toute erreur `console.error`, `pageerror` ou violation `securitypolicyviolation` (CSP).

## Démarche « reconnaissance puis action »

1. Attendre le chargement complet (`networkidle` ou état initial stable) avant d’inspecter le DOM ou de capturer.
2. Utiliser des sélecteurs accessibles et descriptifs (`role`, libellé visible, texte, attributs sémantiques) plutôt que des chemins CSS fragiles.
3. Scénarios à couvrir :
   - réponses IPC arrivant **dans le désordre** (la plus récente gagne) ;
   - **déconnexion pendant un chargement** (purge immédiate, succès tardif ignoré) ;
   - **parcours clavier** complet (`Tab`, `Entrée`/`Espace`, focus restauré) ;
   - audit **`axe-core`** (smoke test, ne remplace pas NVDA / Narrateur) ;
   - **captures des 4 états** (déconnecté, vide, chargement, erreur) aux tailles **`800×600`** et **`1440×900`**.

## Limite de portée

Produire les captures de référence sous **Windows**. Chromium (Playwright) ne remplace ni un essai réel dans **WebView2**, ni dans **WebKit** (macOS/Linux).
