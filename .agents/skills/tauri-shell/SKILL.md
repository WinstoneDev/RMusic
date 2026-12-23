---
name: tauri-shell
description: Fenêtre, tray, raccourcis, instance unique, paramètres et packaging Tauri 2. À utiliser pour tout travail dans src-tauri.
---

- Vérifie la doc Tauri 2 (pas Tauri 1) avant d'utiliser une API ou un plugin.
- Préfère les plugins officiels (single-instance, global-shortcut, window-state).
- Permissions minimales dans capabilities/.
- Code OS derrière #[cfg(target_os)] dans platform/, avec un trait commun.
- Teste sous Windows ; garde la compilation macOS et Linux verte en CI.
