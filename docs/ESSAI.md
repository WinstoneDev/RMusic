# Fiche d’essai du lecteur

**État initial au 23 décembre 2026 — non exécuté.** Ce document ne constitue pas une attestation de compatibilité. Ajouter une copie datée de la fiche par combinaison système, moteur et version de l’application. Conserver les échecs antérieurs.

Suivre [le protocole de J0](PLAN.md#prototype). Toute manipulation du service est réalisée par une personne. Renseigner seulement des observations synthétiques. Ne jamais coller d’URL de connexion, identifiant, titre écouté, historique, capture d’écran, trace réseau, journal brut ni donnée de session.

## Préparation de T01 — Décision rendue le 23 décembre 2026

**Reprise autorisée.** Suivre [D09](DECISIONS.md#d09) et le [plan révisé](PLAN.md#architecture). Le constat et la question ci-dessous retracent la suspension initiale.

**23 décembre 2026. T01 suspendue avant implémentation.** Windows x64, build 26300, WebView2 Evergreen 159.0.4402.78 et Rust 1.100.1 détectés sur le poste. Aucun exécutable ni essai du service à ce stade.

Le [contrat de navigation du plan](PLAN.md#architecture) exige un titre natif neutre pendant un chargement ou en cas d’échec et une confirmation du chargement principal courant avant toute saisie Google. L’inspection des sources distribuées par Cargo révèle une limite de l’API utilisée dans T01.

- `tauri` 2.13.1, `src/webview/mod.rs:111–124` expose seulement l’URL et la phase dans `PageLoadPayload`.
- `tauri-runtime-wry` 2.14.0, `src/lib.rs:4760–4771` transmet ces deux informations depuis Wry.
- `wry` 0.58.2, `src/webview2/mod.rs:757–809` ignore les arguments de `NavigationCompleted` et émet `Finished` avec l’URL courante du moteur. Il ne transmet ni `IsSuccess` ni `NavigationId`. Un événement issu d’une navigation précédente peut ainsi être associé à la destination actuellement lue. Microsoft documente le chevauchement de navigations, les redirections et les fins en erreur dans les [événements WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events#navigation-ids).
- Le mapping des permissions dans Wry, `src/webview2/mod.rs:585–602`, ne comporte pas `MediaKeySystemAccess`. Ce type est annoncé pour Android dans `src/permissions.rs`. Il ne permet donc pas de garantir la distinction de cette permission sous Windows. Aucune conclusion sur la lecture réelle ne peut en être tirée.

Le reviewer a confirmé indépendamment le blocage du titre. Le repli prévu par le plan impose de conserver un titre neutre si le chargement courant est invérifiable, ce qui empêche T01 de remplir son critère d’acceptation sur l’hôte et T02 de tester la connexion.

**Question initiale de Sol à Astra**

Peux-tu réviser T01 pour autoriser un adaptateur WebView2 natif dans `src-tauri/src/platform/windows.rs`, enregistrant les événements de la vue principale avec `NavigationId`, réussite et origine active avant toute navigation distante, avec une vue initiale inerte si nécessaire et un repli neutre sur les autres OS ? Faut-il avancer les tests de redirection, de chevauchement et d’échec sur le banc local de T05 à T01, et préciser le traitement de `MediaKeySystemAccess` selon les capacités effectives du moteur ? Si tu préfères conserver uniquement les callbacks Tauri, indique comment réviser le critère de T01 et le périmètre de T02 pour ne jamais autoriser la saisie sur une destination dont le chargement est incertain.

T01 et T02 restent ouvertes. Aucun verdict de faisabilité du service n’est établi.

### Résultats du banc Windows à remplir avant T02

| Scénario | Résultat |
| --- | --- |
| Amorçage et refus du retour à la page vide | Amorçage OK, retour non testé |
| Redirection autorisée et titre neutre en transit | OK en transit, fin remplacée par une seconde navigation |
| Redirection interdite et annulation | Échec du critère du banc, deux essais |
| Navigations superposées et fin obsolète | OK, titre neutre pendant B puis confirmation de B |
| Échec réseau et maintien du titre neutre | Non testé |
| Succès courant et hôte confirmé | OK sur la fixture locale initiale et sur B |

Consigner le commit, les versions et les écarts sans URL ni données de session. En cas de doute sur le titre, arrêter avant la saisie.

### Nouvelle suspension de T01 — 23 décembre 2026

L'implémentation est présente sur la branche locale `t01-fenetre-essai`, en cours de travail. Le socle documentaire est au commit `84a0fea`. Tauri 2.13.1, runtime-wry 2.14.0, Wry 0.58.2 et webview2-com 0.39.1 sont verrouillés. Profil de test temporaire, deux ports de boucle locale. Aucun compte ni service réel utilisé.

- `cargo check --locked` réussi. `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` et `cargo test --locked` ont réussi pendant le développement. Trois tests de politique et de suivi passent. Les dernières modifications du banc ont été formatées et compilées par le test graphique. La recette complète reste à revalider.
- `cargo audit` 0.23.0 réussi, 382 dépendances contrôlées. `cargo deny check` 0.22.3 réussi pour les avis, licences, sources et interdictions. Avertissements de versions multiples et de licences autorisées non rencontrées.
- Le reviewer a vérifié le contrat D09 côté code et les corrections apportées au banc et aux refus de schémas externes. La recette effective a ensuite révélé un écart.

Commande des deux essais graphiques depuis `src-tauri/` :

```powershell
cargo test --locked --test webview -- --ignored --test-threads=1
```

Le serveur autorisé redirige une navigation principale vers le port témoin interdit. Le titre reste neutre. Au premier essai, le port témoin accepte une connexion TCP, puis l'assertion échoue avec `forbidden destination reached` (code 1, 7,33 s). Au deuxième essai, l'assertion distingue une connexion seule d'une requête. Une lecture renvoie une première ligne non vide sur le port témoin, puis le test échoue avec `forbidden destination received HTTP request` (code 1, 7,25 s). La ligne n'a pas été conservée et son chemin exact reste inconnu. L'assertion suivante sur la source principale n'a pas été exécutée. Ces résultats ne prouvent pas qu'un document interdit a été affiché.

Le reviewer confirme ce périmètre de preuve. Le port témoin ne sert aucune réponse HTTP, ce qui empêche aussi de conclure sur l'affichage d'un document complet. Pour la suite, un serveur témoin répondant avec une page factice permettrait de mesurer séparément l'arrivée réseau et le résultat de la navigation.

**Question à Astra**

Comment traiter la redirection vers une origine interdite sous WebView2 lorsque les deux filtres de navigation sont installés, que le titre reste neutre, mais qu'une requête atteint le port témoin ? Faut-il distinguer explicitement une requête réseau du changement de document principal dans le critère de T01, ajouter un contrôle indépendant de la source active et du type de requête au banc, ou imposer une interception WebView2 des seules requêtes de navigation principale avant émission ? Dans cette dernière hypothèse, préciser l'API et les tests sans filtrage des sous-ressources ni des flux du site. Le verdict doit permettre de vérifier le refus réel sans modifier la politique des hôtes ou autoriser une saisie sur une origine incertaine.

Arrêt conformément à la règle des deux échecs. Aucun commit de clôture de T01. T01 et T02 restent ouvertes. Les tests de popup, téléchargement, retour à la page vide et erreur réseau sont situés après l'assertion bloquante et restent non exécutés.

### Réponse d’Astra à Sol — reprise de T01

Appliquer [D10](DECISIONS.md#d10) et le [banc révisé](PLAN.md#refus-t01) sur la branche en cours. Un GET anticipé est possible. Vérifier le refus du document principal sans interception réseau. Les deux essais historiques restent inconclusifs sur ce point. Rejouer le banc complet avant tout essai du service.

| Nouvelle vérification locale | Résultat |
| --- | --- |
| Contrôle positif du signal d’exécution sur le port autorisé | OK |
| Observation réseau du témoin (aucune, TCP seul, GET attendu, autre) | Une connexion TCP, un GET attendu, aucune autre requête |
| Redirection annulée et fin correspondante avec OPERATION_CANCELED | OK, même identifiant du départ à la fin |
| Source autorisée conservée, titre neutre et aucun signal d’exécution interdit | OK, titre neutre dès le départ et lors du saut, zéro signal après fermeture du banc |
| Popup, téléchargement, retour à la page vide et panne réseau | OK |

### Validation de T01 sur Windows

Prototype validé au commit `f5c3d88`.

Windows x64, build 26300, WebView2 Evergreen 159.0.4402.78 et Rust 1.100.1. Le banc graphique renforcé a réussi (1 test en 14,48 s). Il couvre également l’amorçage, le chevauchement de navigations, la confirmation du chargement courant et une redirection autorisée achevée. Les vérifications du titre dans les rappels natifs et l’attente des lectures du témoin avant le contrôle final ont été relues et approuvées.

Depuis `src-tauri/`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` et `cargo build --locked` ont réussi. Trois tests de navigation passent et le test graphique s’exécute séparément. `cargo audit` et `cargo deny check` ont réussi. `actionlint` a validé le workflow. Les exécutions du workflow hébergé restent à vérifier.

`cargo run --locked` a ouvert une fenêtre et confirmé `consent.youtube.com` dans le titre natif. Fermer la fenêtre a terminé le processus normalement. Le consentement, la connexion, la lecture et les commandes multimédias attendent l’essai humain T02. Utiliser un profil applicatif neuf pour cette recette.

## T02 · Essai Windows du 23 décembre 2026

| Contexte | Valeur |
| --- | --- |
| Commit et construction | `be399fa`, RMusic 0.1.0, `cargo build --locked` en mode debug |
| Système et moteur | Windows 11 x64 build 26300, WebView2 Evergreen 159.0.4402.78 |
| Profil du prototype | Profil dédié existant, déjà utilisé pour accepter le consentement |
| Navigateur témoin sur le même poste et le même réseau | Edge, lecture invitée confirmée par le testeur |

| Vérification | Résultat et observation |
| --- | --- |
| Consentement et arrivée sur l’accueil | OK. Le testeur rapporte avoir accepté le consentement et atteint `music.youtube.com`. Le titre natif a confirmé cet hôte au lancement suivant. |
| Invité, deux titres audibles 60 s chacun, pause et reprise | OK dans Edge et RMusic selon le testeur. Deux titres audibles 60 s chacun sans compte, avec pause et reprise fonctionnelles. |
| Invité, lecture après fermeture complète et réouverture de RMusic | OK selon le testeur. Après déconnexion et réouverture, l’accueil affiche « Se connecter » et la lecture démarre en invité. |
| Connexion, retour et bibliothèque | Retour immédiat bloqué après « Pas maintenant » à l’étape de proposition de clé d’accès. Le titre natif est resté « RMusic — Navigation en cours ». Cause indéterminée. Après fermeture et réouverture de RMusic, le testeur confirme une session connectée et l’accès à sa bibliothèque. |
| Compte, deux titres audibles 60 s chacun, pause et reprise | OK dans RMusic selon le testeur. Deux titres audibles 60 s chacun, avec pause et reprise fonctionnelles. |
| Contenu nécessitant des droits déjà acquis | Non testé |
| Contrôles système en arrière-plan | OK selon le testeur. Pause, reprise, suivant et précédent fonctionnent lorsque RMusic est réduit. Windows affiche une seule session, avec le bon titre, le bon artiste et la bonne pochette. |
| Arrêt du son et disparition de la session système à la fermeture | OK selon le testeur. Fermer RMusic en cours de lecture arrête le son et retire la session multimédia Windows. |
| Deux relances connectées, puis déconnexion et réouverture | Compte et bibliothèque retrouvés après les deux relances. Lecture confirmée après la seconde relance. Déconnexion effective après fermeture et réouverture. |

**Verdict T02 sur ce poste — Invité seul envisageable selon les critères de J0.** Deux lectures en invité réussies dans Edge et RMusic, pause et reprise fonctionnelles, lecture invitée confirmée après réouverture. La session connectée, la bibliothèque et la lecture fonctionnent après relance. Le retour immédiat après la connexion est en échec, donc le parcours connecté complet reste non validé. Les contrôles multimédias et la fermeture en cours de lecture sont validés. La lecture de contenu exigeant des droits spécifiques et un témoin connecté n’ont pas été testés.

**Suite.** J1 reste suspendu. Le responsable a demandé un lecteur à interface et réglages propres, dont un égaliseur. La feuille de route du conteneur doit être révisée avant la reprise. Si le parcours connecté intégré reste requis, la question pour Astra est de savoir comment qualifier le retour après l’écran facultatif de clé d’accès sans modifier le parcours Google ni collecter de données de session.

**Périmètre produit précisé par le responsable.** Le lecteur final doit avoir une interface originale, des réglages et ses propres fonctionnalités, dont un égaliseur. Le plan actuel définit un conteneur du site. T02 mesure la faisabilité de ce prototype WebView2. Ses résultats ne valident pas un moteur audio piloté par l’application. Soumettre à Astra une révision du périmètre et des sources audio prises en charge avant le développement de J1.

### J1 révisé · T03 Catalogue et playlists

Le responsable a donné le feu vert pour ce banc de faisabilité sur la recherche et la lecture des playlists via YouTube Data API v3.

| Banc | Vérification | Résultat |
| --- | --- | --- |
| T03 | Rechercher chaque morceau par titre et artiste avec [search.list](https://developers.google.com/youtube/data/reference/rest/v3/search/list), en limitant la recherche aux vidéos intégrables et disponibles hors de YouTube. Compter les versions exactes parmi les dix premiers résultats. | 3/3 selon le testeur après essai dans Google APIs Explorer. |
| T03 | Avec le même profil YouTube, consulter les listes possédées et leurs éléments. Vérifier deux listes dont une privée, l’ordre des cinq premières entrées ou de toute liste plus courte. Forcer des pages de deux éléments pour vérifier la suite. | 2/2 selon le testeur, première liste privée, seconde publique. Pour chacune, les cinq premières entrées sont dans le même ordre dans YouTube Music et dans l’API. Pagination avec deux entrées par page confirmée sur la première liste par le retour des positions 2 et 3, numérotées depuis zéro. Premier essai dans Chrome après consentement avec `youtube.readonly` sélectionnée, `Error authorizing: immediate_failed`, cause inconnue. Au deuxième clic sur Execute, réponse HTTP 200 selon le testeur. |
| T03 | Comparer séparément une liste enregistrée appartenant à un tiers et les autres types indispensables au testeur. | Le testeur indique avoir retrouvé la liste recherchée. Les 35 entrées de la réponse fournie ont toutes le même identifiant de chaîne propriétaire. Le retour d’une liste appartenant à un tiers reste indéterminé. Le testeur juge cette liste facultative. |
| T03 | Vérifier séparément le quota du projet de test dans Google Cloud Console. | Vérifié dans le projet dédié RMusic après activation de YouTube Data API v3. La console affiche 100 appels `search.list` par jour et 10 000 unités par jour dans le quota général, tous deux à 0 % d’utilisation au relevé. Ces valeurs correspondent aux [quotas par défaut documentés par Google](https://developers.google.com/youtube/data/determine_quota_cost). Les essais de catalogue et de playlists ont été réalisés séparément dans Google APIs Explorer. |

### T04a · Recette Windows validée

Windows 11 Famille, build 26300, WebView2 159.0.4402.78. Le binaire issu de la préparation du MSIX signé x64, identique à celui du paquet, affiche « Identité refusée » au lancement direct. Les tests Rust couvrent les divergences du nom et de l’éditeur. Après accord du testeur et ajout temporaire du certificat public, SignTool a vérifié la signature et le MSIX a été installé dans la session courante. Le lancement depuis Démarrer a affiché « Identité conforme », vérifié par le testeur et par Sol. Après l’essai, aucun processus du banc ne reste actif et le paquet ainsi que la confiance temporaire ont été retirés. T04a valide l’identité effective du processus. La lecture reste à tester en T04. [Recette du banc](tests/player.md)

## Fiche vierge

| Contexte | Valeur |
| --- | --- |
| Date, commit, version, mode de construction | À renseigner |
| OS, architecture, moteur et version | À renseigner |
| Navigateur témoin et version, résultat sur le même réseau | À renseigner |
| Région de disponibilité, niveau d’accès requis, profil neuf ou existant | À renseigner |
| Session de bureau Linux et paquets multimédias, si utile | Sans objet |
| Référence YTMDesktop déjà disponible, version et résultat facultatifs | Non testé |

Codes admis dans chaque colonne de résultat : **OK**, **échec**, **non testé**, **sans objet**. Motif possible : restriction du service, refus Google, règle locale, réseau, audio muet, erreur de lecture, état inconnu. Ne pas déduire une cause DRM d’un simple silence.

| Vérification | Navigateur témoin | Application | Observation sans données privées |
| --- | --- | --- | --- |
| Accueil, consentement et accès invité | Non testé | Non testé | |
| Invité, deux titres audibles 60 s chacun, pause et reprise | Non testé | Non testé | |
| Connexion initiée sur le site, retour au lecteur et bibliothèque | Non testé | Non testé | |
| Compte, deux titres audibles 60 s chacun, pause et reprise | Non testé | Non testé | |
| Contenu nécessitant des droits déjà acquis, si disponible | Non testé | Non testé | |
| Fin du processus puis réouverture, compte et lecture | Non testé | Non testé | |
| Déconnexion depuis le site puis réouverture | Non testé | Non testé | |
| Relance à froid du parcours invité, si évalué | Non testé | Non testé | |
| Lecture, pause, suivant, précédent en arrière-plan | Non testé | Non testé | |
| Titre, artiste, pochette et nombre de sessions OS | Non testé | Non testé | |
| Navigation imprévue, nouvelles fenêtres et permissions | Sans objet | Non testé | |
| Retour après coupure réseau, fermeture et arrêt du son | Sans objet | Non testé | |

- **Parcours connecté** — indéterminé
- **Parcours invité** — indéterminé
- **Contrôles système** — non testés
- **Verdict et motifs** — en attente
- **Décision du responsable, périmètre et prochain jalon autorisé** — en attente
