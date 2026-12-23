# Contribuer à RMusic

Le projet est en phase de faisabilité. Commencez par [le plan](docs/PLAN.md), [les décisions](docs/DECISIONS.md) et [les règles communes](AGENTS.md). Une contribution est bienvenue pour reproduire une limite du moteur, améliorer la documentation ou traiter une tâche ouverte. Ne publiez jamais de données de compte.

## Choisir une tâche

1. Vérifiez le verdict du [prototype](docs/ESSAI.md), les dépendances et les travaux en cours. Avant J0, seules T01 et T02 sont prévues, dans cet ordre. Proposez un changement de périmètre dans une issue avant de le réaliser.
2. Partez de la branche principale à jour dans votre fork ou votre copie de travail. Utilisez une branche par tâche, par exemple `t03-navigation`. Gardez les modifications et leurs tests dans une seule petite PR.
3. Isolez tout code système dans `src-tauri/src/platform/` derrière le contrat commun. Toute nouvelle permission, dépendance ou communication avec la page exige une justification, des tests de refus et une mise à jour des décisions.
4. Si le comportement change, mettez à jour les documents et [CHANGELOG.md](CHANGELOG.md). Dans la PR, précisez le pourquoi, les étapes de test et les OS réellement essayés. Faites relire avant intégration.

Les agents suivent les guides du dépôt : [Tauri](.agents/skills/tauri-shell/SKILL.md), [WebView](.agents/skills/webview-bridge/SKILL.md), [multimédia](.agents/skills/media-controls/SKILL.md), [sécurité](.agents/skills/securite/SKILL.md) et [qualité de PR](.agents/skills/qualite-pr/SKILL.md). Sol délègue seulement les tâches déclarées parallèles et sans fichiers communs. Il appelle [reviewer](.codex/agents/reviewer.toml) avant chaque PR, corrige les défauts sérieux et coche la tâche après vérification. Pour une contribution humaine, demander une revue à un mainteneur.

## Vérifications disponibles dès maintenant

Relire les documents rendus, ouvrir les liens locaux, vérifier les formulaires GitHub et exécuter `git diff --check` et `git diff --cached --check`. Pour une modification de CI, lancer [actionlint](https://github.com/rhysd/actionlint) sur `.github/workflows/ci.yml`. Les trois systèmes contrôlent les fichiers requis. Tant que le dépôt est documentaire, indiquer « Cargo non applicable, manifeste absent ». Ne créez pas de projet factice pour faire passer les tests.

## Dès T01

Installer Git et Rust stable via [rustup](https://rustup.rs/), avec `rustup component add rustfmt clippy`. Suivre les [prérequis Tauri 2](https://v2.tauri.app/start/prerequisites/) adaptés à l’OS.

| OS | Prérequis de développement |
| --- | --- |
| Windows 11 x64 | Outils de génération Visual Studio, charge C++ de bureau et SDK Windows, Rust MSVC, WebView2 Evergreen |
| macOS | Outils de ligne de commande Xcode, Rust pour l’architecture du poste |
| Ubuntu 24.04 | Paquets de construction listés dans [ci.yml](.github/workflows/ci.yml). Pour un essai réel, bureau graphique, audio, GStreamer et bus de session D-Bus opérationnels. |

Depuis la racine du dépôt, ces commandes sont valables sous PowerShell et dans un terminal Unix après création de `src-tauri/Cargo.toml` et de son verrou. T01 génère et versionne `Cargo.lock`. Aucun outillage JavaScript requis.

```sh
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --locked
```

Pour l’essai sur poste réel, exécuter `cargo run --locked` dans le même dossier. Suivre la [fiche d’essai](docs/ESSAI.md). Ne jamais exécuter de PR inconnue avec une session personnelle. La CI ne se connecte pas au service. Les tests utilisent des URL et des données fictives, sans lecteur réel.

Pour les modifications de sécurité, de navigation, de configuration ou de dépendances, installer [cargo-audit](https://rustsec.org/) et [cargo-deny](https://embarkstudios.github.io/cargo-deny/) avec `cargo install --locked cargo-audit cargo-deny`, puis exécuter les deux contrôles suivants depuis `src-tauri/`.

```sh
cargo audit
cargo deny check
```

Vérifier le graphe effectif, les avis de sécurité, les licences et les sources. Expliquer tout écart, limiter et dater toute dérogation. Ne pas neutraliser un contrôle pour obtenir un résultat vert. Joindre les sorties expurgées et les limites observées à la PR.

## Confidentialité et droits

Le site conserve la responsabilité des comptes, du catalogue, des publicités et de la lecture. Aucun accès aux cookies et jetons du site, aux requêtes de médias ou aux formulaires de connexion. Le jeton OAuth propre à RMusic est limité à la lecture seule en mémoire Rust selon [D14](docs/DECISIONS.md#d14). Aucun contournement de l’abonnement ou des protections. En cas de faille, suivre [SECURITY.md](SECURITY.md).

Proposez uniquement des contributions originales ou compatibles avec la [licence MIT](LICENSE). En soumettant votre travail, vous acceptez sa diffusion sous cette licence. Conservez les mentions requises des tiers. Ne copiez ni le code de YTMDesktop ni les ressources graphiques du service.
