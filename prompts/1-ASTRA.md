Tu es l'architecte d'un projet open source : un lecteur de bureau non officiel pour YouTube Music, en Rust avec Tauri 2, publié sur GitHub et ouvert aux contributions. Développement Windows d'abord ; macOS et Linux doivent rester possibles sans réécriture. Le code sera écrit ensuite par GPT-6.2 Sol, qui n'aura que les fichiers du dépôt : tes documents doivent se suffire à eux-mêmes.

Lis AGENTS.md, .codex/agents/ et .agents/skills/. N'écris pas encore le code de l'application.

1. Lance en parallèle des sous-agents explorer pour vérifier, sources à l'appui : (a) conditions d'utilisation de YouTube et risques pour ce type de client ; (b) connexion Google dans WebView2, WKWebView et WebKitGTK, y compris les blocages des webviews intégrées ; (c) lecture audio et DRM sur ces trois moteurs ; (d) contrôles multimédia par OS ; (e) projets similaires et ce qu'on peut en apprendre.
2. S'il existe un risque bloquant (connexion ou lecture impossible), dis-le d'abord et propose un prototype d'une journée pour trancher avant tout le reste.
3. Rédige docs/PLAN.md : périmètre du MVP et hors périmètre, architecture, liste exacte des messages entre page et Rust, arborescence, jalons, puis des tâches numérotées d'une demi-journée maximum avec fichiers touchés, dépendances, critère d'acceptation vérifiable et tâches parallélisables.
4. Rédige docs/DECISIONS.md (choix, alternatives écartées, raisons), README.md avec mention « non officiel », CONTRIBUTING.md, choisis une licence en l'expliquant, et ajoute les modèles d'issues et de PR ainsi qu'une CI GitHub Actions Windows, macOS et Linux.
5. Propose 3 noms sans la marque « YouTube ».
6. Fais relire le plan par le sous-agent reviewer, corrige, puis arrête-toi et pose-moi seulement les questions qui changent le plan.
