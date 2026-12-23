# RMusic

Projet de lecteur de bureau **non officiel** pour YouTube Music, conçu en Rust avec Tauri 2. RMusic est un nom de travail. Le projet est indépendant de Google et de YouTube.

> **Phase de conception.** Le dépôt contient le plan et les outils de contribution. Il n’existe encore ni application à installer ni résultat de test de lecture.

## Première décision

Peut-on ouvrir le site, se connecter, écouter deux titres puis relancer l’application sur Windows 11 ? [Microsoft signale un blocage de l’authentification Google dans WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#google-authentication). La première journée est réservée à cette vérification. La lecture sans compte sera évaluée séparément. Voir le [protocole et les critères d’arrêt](docs/PLAN.md#prototype) et la [fiche de résultats](docs/ESSAI.md).

## Ce que vise la première version

- Une fenêtre dédiée au site, une seule instance et une commande pour revenir à l’accueil.
- La lecture assurée par le site avec les droits du compte. Les touches multimédias, le titre et la pochette seront vérifiés sur le système réel.
- Des liens externes contrôlés et une sortie complète de l’application quand on ferme la fenêtre.

| Plateforme | Moteur système | Objectif |
| --- | --- | --- |
| Windows 11 x64 | WebView2 Evergreen | Prototype puis premier binaire si les essais réussissent |
| macOS | WKWebView | Compilation continue dès le prototype, validation sur Mac ensuite |
| Linux | WebKitGTK 4.1 | Compilation continue dès le prototype, validation sur poste Linux ensuite |

Le site peut changer, refuser une connexion ou limiter la lecture suivant la région et l’abonnement. Le projet n’extrait aucun flux et n’a pas pour objectif de supprimer les publicités, de télécharger des titres ou de contourner Premium ou les DRM. Le moteur gère les données de navigation. L’application ne doit jamais accéder aux cookies ou jetons Google.

## Participer

Lire le [plan par tâche](docs/PLAN.md), les [décisions et leurs sources](docs/DECISIONS.md) et le [guide de contribution](CONTRIBUTING.md). Les signalements de sécurité suivent [une procédure privée](SECURITY.md). Les [changements](CHANGELOG.md) sont suivis par version.

La [CI](.github/workflows/ci.yml) vérifie d’abord les documents du dépôt. Les contrôles Cargo commenceront à la création du manifeste.

## Licence

Le [texte MIT](LICENSE) couvre le travail original des contributeurs. Il ne donne aucun droit sur le service, ses marques ou son catalogue. L’utilisation du site reste soumise aux [conditions de YouTube](https://www.youtube.com/t/terms).
