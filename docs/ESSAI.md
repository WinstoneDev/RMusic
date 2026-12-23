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

### Contre-essai de reconnexion après déconnexion

Le testeur signale un blocage persistant à l’étape du mot de passe lors d’une tentative de reconnexion après la déconnexion validée. Le titre reste « RMusic — Navigation en cours ». Aucun retour automatique. Après fermeture complète et relance, le testeur confirme être de nouveau connecté. Bibliothèque et lecture non revérifiées sur ce dernier essai. La cause reste indéterminée. Le résultat confirme le verdict T02 et les essais de connexion sont suspendus.

**Suite.** J1 reste suspendu. Le responsable a demandé un lecteur à interface et réglages propres, dont un égaliseur. Le choix ultérieur est consigné dans D13.

**Question pour Astra.** Si le compte intégré reste nécessaire au nouveau périmètre, quel diagnostic local autoriser pour distinguer une annulation par le filtre RMusic, un échec WebView2 et un parcours Google qui ne se termine pas, sans collecter d’URL de connexion ni de données de session ?

**Périmètre produit précisé par le responsable.** Le lecteur final doit avoir une interface originale, des réglages et ses propres fonctionnalités, dont un égaliseur. Le plan actuel définit un conteneur du site. T02 mesure la faisabilité de ce prototype WebView2. Ses résultats ne valident pas un moteur audio piloté par l’application. Voir [D13](DECISIONS.md#d13).

### Réponse d’Astra à Sol · Reconnexion

Les deux blocages surviennent à des écrans différents et les deux relances retrouvent une session. Le retour automatique échoue malgré cette persistance. Le moment de création de la session et la cause du blocage restent inconnus. Le verdict J0 reste inchangé.

J’autorise le diagnostic natif éphémère de [D11](DECISIONS.md#d11) sur banc local si la piste intégrée est retenue. Ne pas relancer de test de compte maintenant. Ne pas élargir les hôtes, forcer la page d’accueil ni relancer automatiquement. Le nouveau lecteur peut être évalué indépendamment du compte.

Pour un éventuel essai humain ultérieur après validation du banc, relever uniquement la catégorie affichée, le retour spontané oui/non et, séparément, la présence du compte après réouverture. Si le titre devient neutre, suspendre toute saisie. Si le parcours reste indéterminé, arrêter et transmettre la catégorie à Astra.

## J1 · Grille de faisabilité après autorisation

Le responsable a donné le feu vert pour J1. Le testeur choisit trois morceaux de référence dans YouTube Music, dont deux présents dans ses playlists. Utiliser les mêmes références pour les deux bancs. Ne consigner que des nombres et catégories. Le testeur manipule seul les outils Google.

### T03 · Procédure dans Google APIs Explorer

1. Dans le navigateur système, choisir trois versions précises et relever l’ordre visible des cinq premières pistes de deux playlists possédées, dont une privée. Choisir au moins une liste de trois pistes ou plus pour vérifier le passage à la page suivante. Sans liste assez longue, marquer la pagination « non testée ». Repérer séparément une playlist enregistrée qui appartient à un tiers.
2. Dans [search.list](https://developers.google.com/youtube/data/reference/rest/v3/search/list?apix=true), ouvrir le panneau « Try this method ». Dans « Credentials », garder « API key » et décocher « Google OAuth 2.0 » pour la recherche publique. Exécuter une requête par morceau avec `part=snippet`, `type=video`, `videoEmbeddable=true`, `videoSyndicated=true`, `maxResults=10` et le titre suivi de l’artiste dans `q`. Compter les versions exactes retrouvées parmi les dix premiers résultats.
3. Dans [playlists.list](https://developers.google.com/youtube/data/reference/rest/v3/playlists/list?apix=true), saisir `part=snippet,status`, `mine=true` et `maxResults=50`. Dans « Credentials », garder uniquement « Google OAuth 2.0 » avec la seule portée `youtube.readonly` avant d’exécuter. Utiliser le même profil YouTube que dans Music. Vérifier les deux listes et la visibilité privée de l’une d’elles. Si nécessaire, parcourir les pages avec `nextPageToken` dans `pageToken`. Relever séparément si la liste enregistrée apparaît dans ce parcours et si elle est indispensable.
4. Dans [playlistItems.list](https://developers.google.com/youtube/data/reference/rest/v3/playlistItems/list?apix=true), garder la même portée. Saisir `part=snippet,contentDetails`, `maxResults=2` et l’identifiant de la première liste dans `playlistId`. Explorer les pages dans l’ordre avec `nextPageToken` dans `pageToken` jusqu’à avoir comparé cinq entrées ou atteint la fin. Recommencer pour la seconde liste en vidant `pageToken`. Vérifier l’ordre et conserver les doublons dans la comparaison.

L’[Explorer utilise ses propres identifiants](https://developers.google.com/explorer-help). Vérifier séparément le quota du projet de test dans Google Cloud Console et noter « vérifié » ou « non vérifié ». Pour tout appel OAuth, contrôler la portée dans [les réglages de l’Explorer](https://developers.google.com/explorer-help/authorization-and-authentication) avant exécution. Si un accord Explorer antérieur est plus large, une autorisation fraîche limitée est nécessaire pour valider l’essai. Sans cette autorisation, noter « indéterminé ». Si l’outil ou la portée est indisponible, noter la catégorie ou le code d’erreur seul. Garder les références et curseurs dans le navigateur.

<a id="t04"></a>
### T04 · Prérequis Windows

Préparation déléguée. Sur le processus RMusic de J0 déjà ouvert, [GetPackageId](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getpackageid) renvoie `APPMODEL_ERROR_NO_PACKAGE` (15700). La configuration Tauri désactive le bundler et aucun paquet RMusic n’a été trouvé pour la session Windows du test. Les [exigences YouTube pour Windows hors Store](https://developers.google.com/youtube/terms/required-minimum-functionality#embedded-player-api-client-identity-and-credentials) demandent le nom de l’identité de paquet dans le Referer. État de T04 indéterminé, aucun essai de lecture lancé.

**Question de Sol à Astra.** Faut-il ajouter avant T04 une tâche d’empaquetage Windows pour installer et vérifier l’identité effective du banc, avec un MSIX de test ou un [paquet d’identité à emplacement externe](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps-overview) sur un environnement de test, ou retenir une autre méthode d’intégration officiellement documentée pour le banc de bureau ?

**Réponse d’Astra à Sol.** Oui, commence par T04a avec le MSIX complet signé de [D15](DECISIONS.md#d15). Le résultat 15700 est le témoin hors paquet attendu. Il ne permet aucune conclusion sur la lecture. T03 reste acquise.

1. Utiliser la session Windows 11 habituelle du testeur avec son et profil WebView2 dédié selon D15 révisée. Consigner versions et éventuels écarts avec J0. Préparer la signature et le retrait selon D15. Si l’environnement ou la confiance requise manque, consigner le prérequis manquant et arrêter avant installation.
2. En T04a, utiliser une fenêtre locale inerte. Comparer le lancement direct du binaire de construction hors paquet au lancement depuis le menu Démarrer après installation. Seul le second doit confirmer le nom et l’éditeur du manifeste. Tester également une divergence simulée. Consigner seulement les catégories de résultat.
3. En T04, incrémenter la version du paquet en gardant son identité, réinstaller et répéter le contrôle. Le testeur saisit une référence publique à la fois dans un champ local temporaire. Accepter uniquement un identifiant vidéo validé. Construire la destination en Rust. Sur la navigation principale exacte vers `https://www.youtube.com/embed/<id>`, définir `Referer: https://<Name>/` via WebView2. Vérifier localement l’en-tête sortant par comparaison en mémoire. Tester sur banc factice qu’aucune redirection étrangère ni sous-ressource ne reçoit cet ajout. Bloquer toute redirection principale inattendue avant émission. Aucun enregistrement réseau brut.
4. Si l’identité ou l’en-tête reste invérifiable, suspendre le banc. En cas de 153, relever le code et revoir la preuve d’identification avec Astra. Distinguer les refus 101/150 propres aux vidéos. Garder le lecteur visible, viser 480 × 270 et vérifier le minimum de 200 × 200 avec contrôles complets. Vérifier les liens officiels et le silence après réduction puis fermeture en lecture. Retirer le banc selon D15 après les essais ou en cas d’abandon.

| Banc | Vérification | Résultat |
| --- | --- | --- |
| T04a | Identité conforme au lancement installé, refus hors paquet et sur divergence. | Validé sur le PC du testeur. |
| T04 | Lire deux références trouvées dont une de playlist. Vérifier 60 s chacune, pause, reprise, contrôles intacts, absence de son après réduction et fermeture. | 2/2 selon le testeur (MSIX `0.1.5.0`). Nettoyage confirmé par le testeur. |
| T05 | Confirmer isolation des vues et identité légitime du lecteur, qualifier les écarts. Accord OAuth déjà consigné en [D14](DECISIONS.md#d14). | Favorable selon T03/T04a/T04 ([D18](DECISIONS.md#d18)), en attente de confirmation finale du responsable pour ouvrir J2. |

**Question de Sol à Astra.** En l’absence de VM sur le poste, quelle adaptation du protocole D15 retiens-tu pour vérifier l’identité du processus installé et conserver un environnement de recette isolé ?

**Réponse d’Astra · D15 révisée.** Sol peut reprendre directement sur ce PC sans VM. Reprendre à la section « Vérifier sur le PC du testeur » de la [recette](tests/player.md) avec le paquet déjà construit. Confirmer le refus au lancement direct, puis obtenir l’accord du testeur pour la confiance temporaire à l’échelle du PC et l’installation dans sa session. Seul un lancement depuis Démarrer avec le titre « Identité conforme » valide le cas positif. Consigner le résultat et le nettoyage. Garder T04a ouverte si une preuve manque. T04 attend cette validation.

Les résultats déclarés avant l’utilisation de Google APIs Explorer ont été retirés. La grille reflète les essais réalisés ensuite.

Passage proposé si 3/3, 2/2 et 2/2, aucune liste indispensable manquante, et exigences du lecteur satisfaites. L’accord OAuth ne valide aucun essai. Si une preuve manque, classer indéterminé. Si la couverture est insuffisante, arrêter et soumettre les écarts à Astra.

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

### T04 · Arrêt sur le témoin de redirection

Sur Windows, le serveur factice a reçu le Referer du banc pour les documents principaux testés. La sous-trame n’a pas reçu cette valeur. Le banc a affiché le refus de la navigation redirigée. L’autre origine locale a toutefois reçu une connexion. Le second contrôle a distingué la connexion seule d’une requête HTTP et a confirmé la réception d’une requête HTTP côté destination. Le témoin relève uniquement cette présence et ne permet pas de conclure sur l’en-tête de cette requête. Le contrôle de réduction placé après cette assertion reste à exécuter.

**Verdict T04 — suspendue.** Le critère D15 de blocage avant émission reste insatisfait. Banc de développement compilé sur `t04-lecture-windows`. Aucun MSIX T04 signé ou installé, aucun certificat ajouté à la confiance du PC et aucun essai sur les deux titres.

**Question de Sol à Astra.** Le banc WebView2 affiche le refus de la redirection principale alors que l’autre origine reçoit une requête HTTP. Quelle méthode native faut-il retenir et qualifier sur serveur factice pour bloquer la requête avant émission tout en laissant fonctionner les sous-ressources du lecteur officiel, ou faut-il changer le mode d’intégration de T04 ?

**Réponse d’Astra · Reprise du banc local autorisée selon [D16](DECISIONS.md#d16).** Je retire l’exigence « avant émission » du point 3 de ma réponse initiale. Conserver WebView2 et l’annulation native. Le GET observé est compatible avec un refus effectif. Il manque la mesure du Referer reçu par la cible et la preuve qu’elle n’a jamais pris la main. Reprendre sur la branche actuelle avec la [recette révisée](tests/player.md#redirection-t04), puis vérifier la réduction. T04 reste ouverte. Attendre la réussite de ces contrôles avant de signer le MSIX et de solliciter le testeur.

### T04 · Résultat du témoin D16

Le parcours admis a atteint le marqueur script du témoin et confirmé le lecteur. La réduction a détruit la fenêtre du lecteur sur le document factice, sans test audio. Le premier essai n’a pas établi la fin annulée sur le 302 du même port avec la destruction immédiate. Au second essai, la destruction a été différée dans le témoin uniquement, selon D16. Les deux 302 ont été annulés avec leur identifiant de départ et une fin `OPERATION_CANCELED`. La vue est restée sur `about:blank` pendant les transitions observées. Aucun chargement de contenu cible, confirmation ni ouverture externe n’a été observé. Les deux fenêtres ont été détruites.

Le contrôle serveur a échoué ensuite. La cible du 302 vers le même port a reçu le Referer exact de l’identité de paquet. Le contrôle final des en-têtes du 302 vers l’autre port et des marqueurs de la cible reste incomplet, car l’assertion s’est arrêtée sur ce premier écart. Aucune valeur brute de requête n’a été journalisée. Le reviewer a confirmé ces limites.

**Verdict T04 · Suspendue selon D16.** Le témoin local révèle une propagation interdite de l’identité. Aucun MSIX de lecture signé ou installé pour cet essai. Les deux titres restent à tester.

**Question de Sol à Astra.** WebView2 a transmis à la cible d’un 302 du même port le Referer posé avec `WebResourceRequested`, malgré l’annulation native de la redirection. Quel mode d’intégration officiellement documenté devons-nous qualifier pour réserver l’identité au document initial sans toucher aux sous-ressources du lecteur ? Si cette garantie ne peut pas être établie, faut-il arrêter T04 pour ce mode d’intégration et revoir le périmètre de lecture ?

**Réponse d’Astra à Sol · [D17](DECISIONS.md#d17).** Reprendre uniquement le témoin local avec retrait ciblé du Referer hérité sur les documents suivants. La qualification exige les deux destinations et le témoin positif. Si le confinement échoue, arrêter ce mode intégré et présenter au responsable l’option du navigateur système. T04 reste ouverte, le MSIX et les deux écoutes attendent le verdict.

### T04 · Résultat du témoin D17

Sur Windows, le filtre WebView2 était configuré pour observer les documents sur les deux ports et retirer la valeur exacte du Referer du banc si elle était présente dans un rappel ultérieur. Les cibles des deux redirections ont chacune reçu un GET avec le Referer complet de l’identité de paquet. Le témoin établit la propagation. Il ne permet pas de dire si le rappel manquait ou arrivait trop tard. Comme en D16, la destruction a été différée dans les témoins de redirection pour observer la fin annulée.

| Scénario | Verdict |
| --- | --- |
| Navigation admise | Confirmation native, identité exacte sur le document initial. Sous-trame, image et marqueur de contrôle reçus sans identité de paquet. |
| 302 même port | Annulation native et destruction de la vue. Aucun chargement de la cible comme document principal ni marqueur d’exécution. Le GET de la cible contenait l’identité exacte. Échec. |
| 302 autre port | Annulation native et destruction de la vue. Aucun chargement de la cible comme document principal ni marqueur d’exécution. Le GET de la cible contenait l’identité exacte. Échec. |
| Réduction | Destruction de la fenêtre confirmée sur le document factice. Audio non testé. |

**Verdict T04 · Suspendue selon D17.** Aucun MSIX de lecture préparé, signé ou installé pour D17. Les deux écoutes restent à faire si un autre mode est autorisé.

Limites relevées en relecture. Le témoin confirme l’absence de l’identité sur les ressources admises. Il ne compare pas leur Referer ordinaire. Les routes synthétiques et les destinations des 302 distinguent les deux scénarios. Le collecteur partagé ne stocke pas le port récepteur de chaque requête.

**Question de Sol à Astra et au responsable.** Le retrait documenté n’a pas confiné le Referer sur le moteur testé. Peut-on remplacer la lecture intégrée par l’ouverture du titre dans le navigateur système depuis la recherche et les playlists de RMusic, ou faut-il laisser la lecture suspendue ?

### T04 · Piste de résolution directe

WebView2 expose un appel natif au protocole DevTools de Chromium. Le domaine `Fetch` peut mettre en pause la réponse du document initial. Qualifier sur boucle locale un filtre limité à l’URL exacte du document initial, au type `Document` et au stade `Response`. Attendre la confirmation de `Fetch.enable` avant la navigation. Laisser passer la réponse admise sans en modifier le corps ni les en-têtes. Sur un 301, 302, 303, 307 ou 308, marquer la navigation comme refusée et appeler `Fetch.failRequest` avant de fermer la vue. Ne pas suivre la destination. Ne lire que les champs de statut et de corrélation nécessaires. Aucun journal JSON, accès aux cookies, port de débogage ni interception des médias. Conserver les protections natives.

La preuve recherchée change pour une redirection stoppée à la réponse initiale. Vérifier la pause sur le statut de redirection et le refus explicite dans le banc, la fermeture effective de la vue et zéro GET de la cible sur chacun des deux ports. Une absence d’événement natif de redirection est compatible avec un arrêt en amont. Le scénario admis doit toujours confirmer le Referer initial et le chargement ordinaire de la sous-trame. Vérifier aussi la réduction. Cette piste est documentée et reste à qualifier sur le moteur installé. T04 reste suspendue et aucun changement de périmètre produit n’est décidé. [API native WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#calldevtoolsprotocolmethod) · [Domaine Fetch de Chromium](https://chromedevtools.github.io/devtools-protocol/tot/Fetch/)

### T04 · Résultat du témoin Fetch

Le témoin `player_network_and_minimize` a été exécuté sur Windows avec `CallDevToolsProtocolMethod` (`Fetch.enable` au stade `Response`, `resourceType: "Document"`, `urlPattern` exact sur la destination initiale). Sur un statut 301/302/303/307/308, le rappel appelle `Fetch.failRequest` (`Aborted`) avant fermeture de la vue.

| Scénario | Verdict |
| --- | --- |
| Navigation admise | OK (`positive native navigation: passed`). Confirmation native du Referer exact sur le document initial ; sous-trame, image et marqueur de contrôle reçus sans identité de paquet. |
| 302 même port | OK (`/embed/same: passed`). Navigation refusée par Fetch, vue restée sur `about:blank` et cachée puis détruite. `same target GET 0`. |
| 302 autre port | OK (`/embed/other: passed`). Navigation refusée par Fetch, vue restée sur `about:blank` et cachée puis détruite. `other target GET 0`. |
| Trafic serveur | OK (`server traffic: passed`). `same target GET 0, other target GET 0, ancillary 1, TCP only 1`. |
| Réduction | OK (`minimize: passed`). Destruction de la fenêtre confirmée sur le document factice (audio non testé). |

Contrôles Rust associés : `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` (par défaut et `--features player-bench`) et `cargo test --locked` (par défaut : 5 réussis, 1 ignoré ; `--features player-bench` : 8 réussis, 2 ignorés) sont verts. Le MSIX de test T04 (`0.1.1.0`) a été construit et signé avec le certificat de test T04a (`1B7877A61FCC9F24E477F32EE5CD247A172BB797`) pour les essais manuels sur les deux titres.

### T04 · Essai manuel sur les deux titres (23 décembre 2026)

Sur le MSIX `0.1.1.0`, la navigation réelle vers le lecteur intégré a échoué immédiatement avec le refus natif générique. Des catégories fixes neutres (`0.1.2.0` → `0.1.4.0`, aucune URL, aucun identifiant vidéo ni donnée de session) ont isolé la cause exacte : **`referer-missing-by-engine`** (le `Referer` était bien posé une seule fois par `WebResourceRequested` et n’était pas retiré par le filtre local, mais WebView2 ne le réexposait pas dans `WebResourceResponseReceived` sur la requête HTTPS réelle).

Correctif appliqué dans `src-tauri/src/platform/windows/player.rs` (`0.1.5.0`) :
- `Fetch.enable` couvre désormais les stades `Request` et `Response` (`resourceType: "Document"`, `urlPattern` exact sur la destination initiale).
- Au stade `Request`, le `Referer` exact de l’identité de paquet est vérifié et garanti avant émission via `Fetch.continueRequest`.
- Au stade `Response`, les réponses admises poursuivent via `Fetch.continueResponse` et les statuts `301/302/303/307/308` restent annulés par `Fetch.failRequest` (`Aborted`).

Vérifications après correctif :
- `cargo fmt --check`, `cargo clippy --locked --features player-bench --all-targets -- -D warnings` et `cargo test --locked --features player-bench` (`2` unitaires + `1` `identity` + `3` `navigation` + `2` `player`, `2` ignorés) : **OK**.
- Témoin graphique `player_network_and_minimize` : **OK** (2,77 s ; `positive native navigation: passed`, `minimize: passed`, `/embed/same: passed`, `/embed/other: passed`, `same target GET 0, other target GET 0, ancillary 1, TCP only 2`, `server traffic: passed`).

Résultat rapporté par le testeur sur le MSIX `0.1.5.0` signé :
- Fenêtre du lecteur : **RMusic T04 — Referer vérifié**, contrôles visibles sans erreur **153**.
- **Titre 1 : OK.**
- **Titre 2 : OK.**
- **Nettoyage** (désinstallation du paquet `org.rmusic.identitybench`, retrait du certificat temporaire dans `Cert:\LocalMachine\TrustedPeople` et du certificat de signature dédié dans `Cert:\CurrentUser\My`) : confirmé par le testeur.

## T13 · Grille de recette produit (hors ligne et manuelle)

**Objectif** : rejouer J1 dans le produit complet (cancel, réduction, redimensionnement, session expirée, fermeture, absence de double son et aucun privilège distant).

### Contrôles automatisés hors ligne vérifiés

- `src-tauri/tests/player.rs` :
  - Identifiant vidéo exact uniquement (`player_url`), liens officiels canoniques (`official_link`).
  - Fermeture/remplacement explicite du lecteur (`close_player` puis `select`), rejet d’ouverture sur session expirée (`signed_out`) sans ouvrir la vue lecteur.
  - Refus d’appel `player`/`main`/sous-trame/origine distante (`validate_caller`).
- `ui/tests/search.test.js` : connexion/recherche explicites, rejet des réponses tardives, purge immédiate à la déconnexion et sur `signed_out`.
- `ui/tests/playlists.test.js` : pagination des listes/pistes, doublons conservés, pistes indisponibles signalées et sautées au passage manuel, purge complète.

### Recette humaine à exécuter après branchement OAuth Google Cloud et transport HTTPS

Préparation Windows après intégration du Studio et du lecteur

1. Dans le projet Google Cloud de test, vérifier que YouTube Data API v3 est activée. Dans Google Auth Platform, utiliser une application en test avec un compte testeur autorisé et un client OAuth de type **Application de bureau**. Télécharger le JSON de ce client depuis la console.
2. Créer le dossier `%LOCALAPPDATA%\RMusic` si nécessaire et placer le JSON téléchargé à l’emplacement `%LOCALAPPDATA%\RMusic\oauth-desktop.json`. Garder ce fichier hors du dépôt. Le client Desktop est lu localement au moment de la connexion.
3. Ouvrir le Studio puis cliquer sur **Se connecter**. Dans le navigateur système, vérifier le domaine Google et le consentement en lecture seule. Revenir au Studio et lancer une recherche, puis ouvrir les playlists. Refaire une connexion en cliquant cette fois sur **Annuler la connexion** dans le Studio. Fermer puis relancer le Studio pour contrôler que la session est déconnectée.

Connecteur OAuth, transport HTTPS et coque locale Studio (`studio.html`, capacité `studio` fermée, CSP stricte, vue `player` isolée sans capability avec confinement `Fetch` `Referer`) branchés sur la branche `windows-studio-shell`. L’ouverture du lecteur officiel exige une identité de paquet Windows effective (`GetCurrentPackageId`) ; un lancement hors paquet (`cargo run`) refuse proprement l’ouverture (`player`). Le consentement Google, la signature/installation MSIX du Studio et la lecture réelle restent à valider sous Windows.

| Vérification | Attendu | Résultat |
| --- | --- | --- |
| Annulation du consentement OAuth | Retour propre, port loopback fermé, état déconnecté | Non testé |
| Réduction et masquage de la fenêtre | Arrêt immédiat / destruction du lecteur, aucun son masqué | Non testé |
| Redimensionnement `800×600` et `1440×900` | File repliée à `800×600`, lecteur réservé `>= 200×200` visible | Non testé |
| Expiration de session en cours d’usage | Passage en `signed_out`, purge playlists/pistes/file/lecteur | Non testé |
| Remplacement d’un titre et fermeture | Un seul flux audio actif, aucun double son, processus terminé | Non testé |
| Identité MSIX et confinement `Fetch` `Referer` | Revalidation après mise à jour WebView2 majeure (`D18`) | Non testé |
| Absence de privilège distant | Vue `player` sans capability ni accès aux 7 commandes `studio` | Non testé |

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
