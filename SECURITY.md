# Signaler un problème de sécurité

Pour une fuite de données, une navigation dangereuse, une permission Tauri excessive ou une faille d’une dépendance, ne créez pas d’issue ni de PR publique.

Sur GitHub, ouvrez **Security → Advisories → Report a vulnerability** dans le dépôt. Si ce bouton manque, demandez l’activation du signalement privé aux responsables sans divulguer la faille. Les responsables doivent [activer ce canal](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/configure-vulnerability-reporting/configure-for-a-repository) avant de solliciter des rapports.

Indiquez le commit, le système, la version du moteur, l’effet observé et des étapes minimales avec des données fictives. Ne joignez ni session, ni cookie, ni jeton, ni URL complète de connexion, ni trace réseau, ni profil, ni capture de compte. Ne soumettez jamais vos identifiants aux responsables du projet.

Il n’y a pas encore de version publiée. Les rapports portent pour l’instant sur les branches locales/principale. La surface IPC est fermée à sept commandes réservées à la vue locale `studio` ; la vue `player` n’a aucun droit IPC. Le jeton OAuth applicatif (`youtube.readonly` uniquement) reste exclusivement en mémoire du processus Rust, sans stockage sur disque ni jeton de renouvellement. Les responsables reproduisent hors ligne quand c’est possible, préparent un test de régression et coordonnent la correction avant toute divulgation.
