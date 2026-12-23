# RMusic

Projet de lecteur de bureau **non officiel** pour YouTube Music, conçu en Rust avec Tauri 2. RMusic est un nom de travail. Le projet est indépendant de Google et de YouTube.

**Prototype Windows.** La lecture invitée fonctionne sur le poste testé. Après deux blocages pendant la connexion, la session était disponible à la relance. Le retour automatique reste non validé. Voir la [fiche d’essai](docs/ESSAI.md).

## Objectif du lecteur

RMusic vise une interface originale pour rechercher de la musique, écouter dans un lecteur YouTube officiel visible et parcourir ses playlists. Le [prochain jalon](docs/PLAN.md) vérifiera la couverture du catalogue et des playlists du compte. La correspondance avec YouTube Music reste à mesurer. Les fichiers locaux sont exclus.


| Plateforme | Moteur système | Objectif |
| --- | --- | --- |
| Windows 11 x64 | WebView2 Evergreen | Prototype puis premier binaire si les essais réussissent |
| macOS | WKWebView | Compilation continue dès le prototype, validation sur Mac ensuite |
| Linux | WebKitGTK 4.1 | Compilation continue dès le prototype, validation sur poste Linux ensuite |

Le site peut changer, refuser une connexion ou limiter la lecture suivant la région et l’abonnement. Le projet n’extrait aucun flux et n’a pas pour objectif de supprimer les publicités, de télécharger des titres ou de contourner Premium ou les DRM. Le moteur gère les données de navigation. RMusic ne lit ni les cookies ni les jetons du site. Pour consulter les playlists privées, le futur client Rust utilisera un jeton OAuth en lecture seule, uniquement en mémoire pendant la session.

## Participer

Lire le [plan par tâche](docs/PLAN.md), les [décisions et leurs sources](docs/DECISIONS.md) et le [guide de contribution](CONTRIBUTING.md). Les signalements de sécurité suivent [une procédure privée](SECURITY.md). Les [changements](CHANGELOG.md) sont suivis par version.

La [CI](.github/workflows/ci.yml) vérifie d’abord les documents du dépôt. Elle vérifie aussi le prototype Rust sur les trois systèmes.

## Licence

Le [texte MIT](LICENSE) couvre le travail original des contributeurs. Il ne donne aucun droit sur le service, ses marques ou son catalogue. L’utilisation du site reste soumise aux [conditions de YouTube](https://www.youtube.com/t/terms).
