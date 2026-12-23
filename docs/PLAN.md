# Plan de réalisation

> **Résultat de J0 sous Windows.** La lecture invitée est validée. Le retour immédiat après connexion a bloqué, puis le compte et la bibliothèque sont redevenus accessibles après relance. **J1 reste suspendu** en attendant la révision du périmètre produit. Voir la [fiche d’essai](ESSAI.md).

<a id="prototype"></a>

## J0 — Une journée pour décider

Deux tâches successives de quatre heures, sur Windows 11 x64 avec WebView2 Evergreen à jour. La cible de départ est un lecteur **avec compte**, comparable au parcours principal de YTMDesktop. Un résultat invité seul exige une décision de périmètre.

### Matin · T01

Construire le plus petit exécutable Tauri 2 permettant l’essai. Une fenêtre, première destination distante fixe `https://music.youtube.com/`, moteur standard, aucun pont applicatif, règles de sécurité ci-dessous installées **avant** le premier chargement distant. Aucune fenêtre générée en plus dans la configuration. Utiliser un profil propre géré par le moteur, distinct du navigateur personnel. Prévoir un environnement de test local isolé, sans extension ni débogage distant.

### Après-midi · T02

1. Relever versions et commit dans [ESSAI.md](ESSAI.md). Dans un navigateur pris en charge sur le même poste et le même réseau, confirmer les droits et la lecture. Si YTMDesktop est déjà installé, on peut comparer le même parcours et consigner sa version. Ne jamais en importer le profil.
2. Sur un profil vierge, traiter le consentement normalement. Essayer deux titres différents disponibles sans compte. Pour chaque titre, déclencher la lecture par clic, vérifier **60 secondes audibles** et une pause puis une reprise. Fermer le processus et vérifier une nouvelle lecture en invité. Un écran imposant une connexion est un résultat à consigner.
3. Depuis le bouton de connexion du site, observer le parcours normal avec un compte de test autorisé. Le testeur humain saisit lui-même les données et le second facteur, uniquement après confirmation de l’hôte exact `accounts.google.com` dans le titre natif et chargement complet de la page principale, hors plein écran. Ne rien saisir en cas de sous-trame douteuse, d’alerte TLS, de redirection en cours ou de destination invérifiable. Aucun secret pour l’agent. Arrêter au premier refus ou doute. Ne pas construire de requête OAuth, changer l’agent utilisateur ou forcer une redirection. Distinguer une destination rejetée par notre filtre d’un refus de Google.
4. Si le site revient connecté, vérifier la bibliothèque puis réessayer les deux lectures. Si un contenu exigeant des droits spécifiques est disponible et autorisé, le comparer au témoin. Ne jamais tenter d’obtenir des droits supplémentaires. Une erreur de lecture ne prouve pas une panne de DRM.
5. Mettre la fenêtre en arrière-plan avec une file d’au moins trois titres et sans autre lecteur actif. Comparer les commandes disponibles sur le site et sur le système. Quitter entièrement, relancer deux fois, vérifier le retour du compte, l’absence d’écran figé et la reprise manuelle du son. Se déconnecter par le site, fermer et vérifier que le compte n’est plus actif.
6. Remplir la fiche sans traces brutes. Tester chaque parcours possible même si l’autre échoue. En cas de manque de temps, de compte ou de témoin valable, marquer les cases restantes « non testé ». **À huit heures, arrêter le prototype.**

| Verdict à consigner | Condition vérifiable | Suite |
| --- | --- | --- |
| Connecté validé sur ce poste | Témoin valide, connexion et retour, bibliothèque, deux lectures, deux relances connectées, déconnexion effective, aucun contournement | J1 autorisé pour ce périmètre. Refaire le test avant diffusion. |
| Invité seul envisageable | Deux lectures et relance invité réussies, compte refusé ou non validé | Suspendre J1. Reprendre uniquement si le responsable accepte explicitement le mode invité, sans promesse de bibliothèque. Désactiver alors les routes de connexion dans T03. |
| Arrêt | Aucun parcours acceptable ne lit les deux titres malgré un témoin positif, ou obligation de contourner une restriction | Ne pas construire le reste. Proposer le site dans le navigateur ou sa PWA comme changement de produit. |
| Indéterminé | Témoin défaillant, filtre local en cause, environnement incomplet ou test incomplet sans parcours validé | Identifier le test manquant ou la règle à revoir. Aucune extension automatique de la liste de confiance. J1 reste suspendu. |

Si un parcours requiert un contenu non testé ou illisible, l’exclure explicitement du périmètre validé. Un échec des touches système seul est une limite à documenter. Une fuite de session, une commande distante accessible ou une navigation hors politique bloque tout passage au jalon suivant.

## Produit minimal

**Inclus sur Windows** — site officiel dans une fenêtre redimensionnable, recherche, file et lecture fournies par le site, parcours validé en J0, commandes natives Accueil, Ouvrir dans le navigateur et Quitter, liens externes contrôlés, instance unique, arrêt du son à la fermeture. Réduire conserve le comportement autorisé par le site. Les touches multimédias et informations système sont annoncées uniquement pour les cas validés. Livrable prévu : exécutable Windows x64 de préversion pour un poste équipé de WebView2, avec instructions et somme de contrôle.

**Hors périmètre** — lecteur audio maison, API privée, extraction, téléchargement, modification des publicités, contournement des DRM ou de Premium, proxy, réécriture du site, client OAuth, import de session, historique local, télémétrie, Discord, thèmes, extensions, mini-lecteur, zone de notification, raccourcis globaux, installateur, signature et mise à jour automatique. Pas de binaire macOS ou Linux annoncé avant validation locale.

## Architecture

| Responsabilité | Contrat |
| --- | --- |
| Site dans la WebView `player` | Le site seul gère connexion, interface, consentement, abonnement, lecture, file et Media Session. Traiter toutes les pages et sous-trames comme non fiables. |
| `main.rs`, `lib.rs`, `window.rs` | Une seule `WebviewWindow`. Poser les filtres Tauri avant `build`, puis installer le suivi natif sur la vue inerte avant de charger le site. Aucun serveur local dans le lecteur. |
| `platform/{mod,windows}.rs` | Isoler le suivi WebView2 derrière un contrat commun. Sur les moteurs sans suivi validé, titre neutre, parcours invité seul et routes de compte refusées. |
| `navigation.rs` | Fonction déterministe sur URL typée et mode du produit. Décisions internes Autoriser, Refuser ou ProposerExterne. Aucune I/O ni chaîne de commande. |
| `menu.rs`, `external.rs` | Actions natives et confirmation des destinations externes. Le lien du menu vers le navigateur est toujours l’URL d’accueil fixe. Aucune transmission de session. |
| `platform/mod.rs` | Un trait Rust `MediaBackend` avec `start` et `stop` idempotents et un résultat « géré par le moteur » ou « indisponible ». Un adaptateur par OS sélectionné ici par `#[cfg(target_os = …)]`. Aucune deuxième session si le moteur pilote déjà le système. |
| CI et tests | Politique et cycle de vie testables hors réseau. Les essais humains qualifient séparément les moteurs et la lecture. |

Aucun appel Win32, Cocoa ou D-Bus ni branche conditionnelle par OS hors de `src-tauri/src/platform/` dans le code applicatif. Rust stable, Tauri 2, manifeste et verrou Cargo sous `src-tauri/`. Vérifier les méthodes sur la version résolue, référencée dans le verrou. Les erreurs remontent sans URL, titre, chemin personnel ni données de session. Aucun `unwrap` sur des entrées ou services externes.

### Liste exhaustive des messages entre la page et Rust · J0 à J4

| Sens | Messages applicatifs autorisés | Charge utile |
| --- | --- | --- |
| Page → Rust | **Aucun** (ensemble vide) | Aucune |
| Rust → page | **Aucun** (ensemble vide) | Aucune |

Aucune commande `invoke` applicative, aucun événement Tauri échangé avec la page, aucun `postMessage` traité, script injecté par le projet, `eval`, lecture du titre ou du DOM, schéma personnalisé ou serveur de commande. Pas d’IPC pour transférer le morceau, l’image ou un ordre de lecture. Les éventuels mécanismes internes de Tauri ne sont pas un contrat offert au site. Ne pas déduire leur absence de `withGlobalTauri: false`.

**Événements natifs distincts de l’IPC.** Les seuls échanges nécessaires à la politique du conteneur sont les suivants. Les champs non nécessaires fournis par le moteur sont ignorés.

| Entrée de l’hôte | Donnée exploitée | Réponse |
| --- | --- | --- |
| `on_navigation` | URL analysée par le moteur | Booléen d’autorisation, refus immédiat si externe |
| `on_new_window` | URL de destination | `Deny` dans tous les cas, proposition externe seulement si admissible |
| `on_download` | Nature de l’événement | `false` à la demande, ignorer la fin |
| `on_page_load` | Phase uniquement | Annuler les confirmations au départ. `Finished` ne valide jamais le titre. |
| WebView2 principal · `NavigationStarting`, `NavigationCompleted` | Identifiant de navigation, origine autorisée, annulation et succès | Appliquer le protocole de [D09](DECISIONS.md#d09). Seul ce suivi peut confirmer le titre Windows. |
| WebView2 · `LaunchingExternalUriScheme` | Aucune donnée de destination | Annuler systématiquement les demandes de lancement par le système, y compris depuis les sous-trames. |
| `on_permission_request` | Type réellement transmis | `Default` pour `Autoplay` et `MediaKeySystemAccess` si explicitement identifiés. `Deny` pour tout le reste, y compris `Other`. |
| Menu natif ou seconde instance | Identifiant local du menu ou notification sans arguments | Accueil fixe, navigateur, sortie ou restauration de la fenêtre existante |

**Ordre obligatoire de T01** — voir [D09](DECISIONS.md#d09) pour le suivi et [D10](DECISIONS.md#d10) pour la portée du refus des redirections.

1. Construire la vue avec `WebviewUrl::External` sur `about:blank`, titre neutre. Seul cet amorçage interne unique fait exception au filtre HTTPS. Refuser toute destination distante pendant l’installation et fermer définitivement cette exception avant de lancer l’accueil.
2. Sur Windows, via `with_webview`, enregistrer les deux gestionnaires principaux dans le thread de la vue. Déclencher l’accueil depuis la séquence de réussite de l’installation. Le simple retour de `with_webview` ne suffit pas. Si l’installation échoue, interrompre le démarrage. Conserver les abonnements pendant la vie de la vue et les retirer à la fermeture.
3. À chaque départ et redirection, effacer immédiatement le titre précédent (« Navigation en cours »), réappliquer le filtre et remplacer la destination attendue, même à identifiant inchangé. Conserver seulement l’identifiant et l’origine admise. Une annulation ou un refus invalide la tentative. Préserver tout refus antérieur du filtre Tauri.
4. Ignorer sous-trames et fins obsolètes. Confirmer une seule fois l’hôte si l’identifiant correspond à la tentative active, que `IsSuccess` est vrai et que la source principale relue est autorisée et de même origine que la dernière destination attendue. Consommer cette tentative même en cas d’échec. En cas de doute, garder un titre neutre. Si la neutralisation du titre échoue, bloquer la navigation et fermer la vue. Ne jamais utiliser le titre HTML. Toute mise à jour différée doit revérifier la tentative active.
5. Le titre confirme uniquement l’origine du document principal. Appliquer les précautions de T02 à chaque saisie. Faute de confirmation, classer la connexion indéterminée.

Ne pas traiter les événements de la page comme des clics de confiance. L’API Media Session va du site au moteur puis au système. Une touche revient au site via le moteur. Si une commande manque, la laisser indisponible et conserver l’interface du site. Toute évolution imposant un pont requiert une nouvelle décision et un contrat de messages avec origine, type, taille maximale, fréquence, erreurs et tests de refus **avant** implémentation.

### Politique de sécurité et navigation

1. Zéro commande applicative enregistrée, zéro capability pour `player` ou une origine distante. Supprimer les permissions d’exemple et vérifier tous les fichiers autochargés de `capabilities/`. Ne pas accorder `core:default`, accès aux fichiers, shell, presse-papiers, ouverture d’URL ou événements. Conserver la CSP du site intacte. La CSP Tauri des ressources locales ne protège pas ce site distant. Aucun contenu local actif dans le MVP.
2. Accepter uniquement des URL analysées, HTTPS, port effectif 443, sans identifiant ni mot de passe, hôte ASCII canonique exact. Pas de joker ni correspondance par sous-chaîne. Comparer chaque navigation et chaque redirection observable. Tester aussi les redirections réelles du moteur. Si une sortie de la liste échappe au contrôle, bloquer la livraison sur cet OS et isoler le correctif dans `platform/`. Ce filtre ne réécrit ni les sous-ressources ni les flux réseau du site.
3. Liste initiale fermée pour la vue principale, inspirée du parcours YTMDesktop. Tout écart est un résultat de test. Après amorçage, l’accueil est la seule adresse distante que l’hôte charge de sa propre initiative.

| Hôte exact | Chemin admis | Mode |
| --- | --- | --- |
| `music.youtube.com` | Tous | Les deux |
| `consent.youtube.com`, `consent.google.com` | Tous, consentement du site | Les deux |
| `accounts.google.com`, `accounts.youtube.com` | Parcours du site, tous chemins sur ces deux hôtes | Essai connecté et mode connecté uniquement |
| `www.youtube.com`, `youtube.com` | Exactement `/signin` ou `/signin_prompt` | Essai connecté et mode connecté uniquement |

4. Aucun nouvel onglet interne. En J0, refuser le reste sans lancer de programme externe. Dès J1, les liens ordinaires HTTPS refusés par la liste peuvent être proposés dans le navigateur système. Conditions cumulatives : source vérifiée sur l’hôte musical, destination publique admissible, taille sérialisée ≤ 2 048 octets, aucun paramètre, fragment, identifiant, port atypique, IP, nom local, route de connexion ou domaine de compte. Ne rien proposer si la source est indéterminée. Afficher l’hôte et le chemin en texte natif, confirmer chaque ouverture hors du rappel de navigation, une seule proposition à la fois. Refus par défaut, expiration après 30 secondes ou changement de page annule la demande. Aucun lancement par simple redirection. Quand le moteur ne distingue pas un clic, conserver seulement la commande native vers l’accueil. Les autres schémas, URL sensibles et redirections bloquées ne doivent jamais être transmis à l’OS.
5. Aucune lecture, copie, persistance applicative ou journalisation de cookies, jetons, formulaires, en-têtes ou URL de session. Seul le moteur gère son magasin de navigation. Ne pas pointer vers le profil personnel. Pas d’outils développeur en production. La fermeture détruit la fenêtre et termine le processus. En cas d’échec réseau, laisser l’erreur du moteur visible et permettre Accueil ou Quitter sans boucle de reconnexion.

## Arborescence cible

Les éléments sous `src-tauri/`, les reçus de test par OS et les guides de livraison sont à créer par les tâches. Il n’y a pas de paquet JavaScript à installer.

```text
.
├── AGENTS.md · .agents/skills/ · .codex/agents/ · prompts/
├── README.md · CONTRIBUTING.md · LICENSE · SECURITY.md · CHANGELOG.md
├── .github/
│   ├── workflows/ci.yml
│   ├── ISSUE_TEMPLATE/{bug.yml,feature.yml,config.yml}
│   └── pull_request_template.md
├── docs/
│   ├── PLAN.md · DECISIONS.md · ESSAI.md
│   ├── tests/{securite,windows,macos,linux}.md
│   └── LIVRAISON.md
└── src-tauri/
    ├── Cargo.toml · Cargo.lock · build.rs · tauri.conf.json · deny.toml
    ├── icons/{icon.ico,icon.png}
    ├── capabilities/           (vide, aucun fichier requis)
    ├── src/
    │   ├── main.rs · lib.rs · window.rs · navigation.rs
    │   ├── external.rs · menu.rs · instance.rs
    │   └── platform/{mod,windows,macos,linux}.rs
    └── tests/
        ├── {navigation,permissions,instance,external,media,webview}.rs
        └── fixtures/{main,frame}.html
```

## Ordre de travail pour Sol

Lire [AGENTS.md](../AGENTS.md), les [décisions](DECISIONS.md) et [CONTRIBUTING.md](../CONTRIBUTING.md). Lire les guides correspondant aux fichiers. Traiter le premier jalon ouvert dont les prérequis sont satisfaits. Ne jamais interpréter une case de test cochée comme une autorisation de poursuivre en cas de verdict négatif. Après deux échecs sur un même problème ou une hypothèse infirmée, arrêter cette tâche, noter la preuve expurgée et la question pour l’architecte.

Chaque ligne correspond à **une branche et une petite PR** avec ses tests et relecture. Durées maximales par personne, contrôles inclus, hors attente de la CI et des validations humaines. Si une tâche doit dépasser quatre heures, la scinder avant de continuer. `S/` désigne `src-tauri/`, `R/` désigne `src-tauri/src/`, accolades = fichiers distincts. Les chemins de la colonne fichiers sont relatifs à la racine.

Le coordinateur seul met à jour `docs/PLAN.md` et, si nécessaire, `CHANGELOG.md` à l’intégration de chaque tâche. Les agents ne modifient jamais ces deux fichiers en parallèle. Respecter trois agents maximum et des fichiers disjoints. Un tiret signifie travail séquentiel. Les numéros de la dernière colonne indiquent les seules tâches qu’on peut lancer en même temps, une fois leurs dépendances satisfaites.

### J0 · Décision de faisabilité Windows

| Tâche et plafond | Fichiers à créer ou toucher | Dépendances | Critère d’acceptation vérifiable | Parallèle |
| --- | --- | --- | --- | --- |
| [x] T01 · Fenêtre d’essai, 4 h | `S/{Cargo.toml,Cargo.lock,build.rs,tauri.conf.json,deny.toml,icons/icon.ico,icons/icon.png}`, `R/{main,lib,window,navigation}.rs`, `R/platform/{mod,windows}.rs`, `S/tests/{navigation,webview}.rs`, `docs/ESSAI.md`, `.github/workflows/ci.yml` | Aucune | `cargo run --locked` depuis `S/` ouvre une seule vue distante. Hôte actif lisible dans un titre natif contrôlé par Rust. Tester hôte légitime, faux suffixe, HTTP, popup et téléchargement. Exécuter le banc minimal ci-dessous et consigner les résultats avant T02. Aucun droit distant. Remplacer le mode documentaire de CI par l’obligation du manifeste et du verrou. | — |
| [x] T02 · Essai humain, 4 h | `docs/ESSAI.md` | T01, poste Windows et testeur | Remplir la fiche, noter les échecs et le verdict selon J0. Une case non testée ne compte jamais comme réussite. Arrêt obligatoire à la fin de la journée. | — |

### J1 · Conteneur Windows utilisable

Condition commune : verdict J0 compatible avec le périmètre, décision écrite dans la fiche. Si l’essai invité seul est retenu, supprimer les routes du compte dans T03.

| Tâche et plafond | Fichiers à créer ou toucher | Dépendances | Critère d’acceptation vérifiable | Parallèle |
| --- | --- | --- | --- | --- |
| [ ] T03 · Politique définitive, 3 h | `R/navigation.rs`, `S/tests/navigation.rs` | T02 et décision | Tester tous les hôtes et chemins des deux modes, puis hôte trompeur, point final, identifiants, port 444, IDN ressemblant, schéma local, URL avec `@`, redirection externe et absence de trace sensible. | T04, T05 |
| [ ] T04 · Instance unique, 3 h | `S/{Cargo.toml,Cargo.lock,deny.toml}`, `R/{lib,instance}.rs`, `S/tests/instance.rs` | T02 et décision | Enregistrer `single-instance` en premier. Deux lancements, dont un avec une URL arbitraire, restaurent la même fenêtre sans traiter les arguments ni démarrer un second son. Tester la décision de restauration sans interface graphique. | T03, T05 |
| [ ] T05 · Banc de test isolé, 4 h | `docs/tests/securite.md`, `S/tests/webview.rs`, `S/tests/fixtures/{main,frame}.html` | T02 et décision | Étendre le banc graphique de T01 avec deux origines locales factices sur ports distincts. Reproduire redirection, titre obsolète, sous-trame, popup, permissions, téléchargement et refus IPC. Documenter commande et résultats attendus. Aucun compte réel. | T03, T04 |
| [ ] T06 · Liens externes, 4 h | `S/{Cargo.toml,Cargo.lock,deny.toml}`, `R/{lib,window,external}.rs`, `S/tests/external.rs` | T03, T04, T05 | Désactiver l’interception JS du plugin opener. Avec un lanceur factice, vérifier zéro ouverture après refus, requête sensible, redirection, expiration ou double demande, une seule pour une confirmation valable. Si le moteur ne fournit pas de source sûre, tester le repli sur le menu. | — |
| [ ] T07 · Menu et fermeture, 3 h | `R/{lib,menu,window}.rs`, `docs/tests/windows.md` | T06 | Tester Accueil après panne réseau, ouverture externe de l’accueil seul, réduction sans deuxième lecteur, fermeture et Quitter sans processus ni son résiduels. | T08 |
| [ ] T08 · Garde-fous et dépendances, 3 h | `S/tests/permissions.rs`, `S/deny.toml`, `.github/workflows/ci.yml` | T06 | Test hors ligne en échec si une capability distante ou permission imprévue réapparaît. Ajouter sur Ubuntu `cargo audit` et `cargo deny check`, politique de licences justifiée et outils versionnés. Vérifier les trois builds. | T07 |
| [ ] T09 · Recette du conteneur, 3 h | `docs/tests/{securite,windows}.md` | T07, T08 | Exécuter le banc T05 avec les gestionnaires définitifs et le parcours choisi sur Windows. Vérifier aussi profil et journaux. Aucun appel de commande depuis une page ou une sous-trame de test, aucun document principal interdit activé ou exécuté (D10), aucune trace privée. Consigner chaque résultat, bloquer en cas d’écart. | — |

**Banc minimal T01.** Dans `S/tests/navigation.rs`, simuler A puis B, fin tardive de A, succès de B, doublon, annulation, erreur de lecture de la source, origine discordante et redirection à identifiant constant. Dans `S/tests/webview.rs`, exécuter sur Windows un test graphique explicite avec les mêmes gestionnaires et un profil temporaire. Depuis `S/`, lancer `cargo test --locked --test webview -- --ignored --test-threads=1`. Utiliser une origine locale autorisée par le banc seul, une réponse retardée remplacée par une seconde navigation, une redirection interne, une redirection vers un port interdit et une réponse interrompue avant les en-têtes. Contrôler le titre natif durant chaque transition et après échec. Seule la fin valide courante affiche l’hôte. Vérifier aussi le refus de revenir à `about:blank`. Consigner les scénarios non reproduits. Toute ambiguïté bloque la saisie.

<a id="refus-t01"></a>

**Redirection refusée sous Windows (D10).** Remplacer l’assertion d’absence de trafic par les contrôles suivants dans `S/tests/webview.rs`.

1. Partir d’un document autorisé confirmé et stable. Avant la redirection, installer des observateurs natifs de test en lecture seule sur la vue principale. Servir en parallèle sur le second port une vraie réponse HTML 200 à `/trap`. Son script local demande `/executed` s’il s’exécute. Valider ce signal sur le port autorisé en contrôle positif, avec un compteur distinct et sans cache.
2. Distinguer connexion TCP, requête `GET /trap` et signal d’exécution. Classer uniquement la première ligne synthétique en mémoire, sans conserver de données brutes. Un GET seul est informatif. Accepter aussi l’absence de requête ou la fermeture anticipée de la connexion.
3. Exiger un `NavigationStarting` redirigé vers le port témoin avec annulation effective après les filtres, puis `NavigationCompleted` de même `NavigationId`, `IsSuccess=false` et `WebErrorStatus=OPERATION_CANCELED`. Attendre cet événement avec délai maximal, sans lancer une navigation concurrente qui pourrait elle-même provoquer l’annulation.
4. À chaque `SourceChanged` et `ContentLoading` principal, puis à la fin, vérifier que la source reste celle du document autorisé précédent. Exiger un titre neutre dès le départ et après annulation, et zéro signal d’exécution du témoin jusqu’à la fermeture du banc. Toute activation même transitoire, exécution, confirmation indue ou preuve manquante bloque T02. Consigner séparément les résultats dans [ESSAI.md](ESSAI.md).

**Isolation dès T01 et extension en T05.** Dès T01, séparer la politique des gestionnaires pour les tester avec une liste d’origines fournie par le banc uniquement. Dès T01, le banc utilise un profil éphémère, deux serveurs sur la boucle locale avec ports dynamiques et une seule origine principale autorisée. L’autre est un témoin de refus pour les redirections et, en T05, sert la sous-trame de test. Vérifier la politique HTTPS de production à part dans T03. Ne jamais désactiver la validation TLS, ajouter une adresse locale à la configuration livrée ni inclure ces pages dans le binaire. Compiler les tests graphiques en CI, réserver leur exécution explicite aux postes avec bureau. Vérifier le refus effectif des commandes, y compris depuis la sous-trame.

### J2 · Contrôles multimédias sans doublons

| Tâche et plafond | Fichiers à créer ou toucher | Dépendances | Critère d’acceptation vérifiable | Parallèle |
| --- | --- | --- | --- | --- |
| [ ] T10 · Mesure Windows, 2 h | `docs/tests/windows.md` | T09 | Contrôler lecture, pause, suivant, précédent, titre, artiste, pochette, état après changement et disparition de la session à la fermeture. Une pression ne produit jamais deux transitions. Noter les fonctions absentes. | T11 |
| [ ] T11 · Contrat commun, 3 h | `R/{lib,platform/mod,platform/windows,platform/macos,platform/linux}.rs`, `S/tests/media.rs` | T09 | Délégation au moteur par défaut sur les trois OS. Avec un faux adaptateur, tester démarrage et arrêt répétés, panne sans arrêt du lecteur et absence de double enregistrement. Aucune dépendance multimédia ajoutée. | T10 |
| [ ] T12 · Décision multimédia, 1 h | `docs/DECISIONS.md`, `README.md` | T10, T11 | Publier la matrice observée. Si lacune, laisser la commande au site et documenter la limite. Si un remplacement devient indispensable, suspendre J3 jusqu’à une nouvelle décision sur le pont et les droits. | — |

### J3 · Préversion Windows

**Recette commune à T15–T17.** Sur le commit retenu, exécuter une seule fois les manipulations de T02 applicables au mode livré, les contrôles de sécurité de T09 sur le banc correspondant au même commit et les mesures de T10. Ne pas reconstruire le prototype. Si le mode est invité, vérifier le refus de la route de connexion sans saisir d’identifiants. En mode connecté, tester les deux relances et la déconnexion. Consigner séparément les résultats sur le binaire et sur le banc.

| Tâche et plafond | Fichiers à créer ou toucher | Dépendances | Critère d’acceptation vérifiable | Parallèle |
| --- | --- | --- | --- | --- |
| [ ] T13 · Construction de production, 3 h | `docs/LIVRAISON.md`, `S/tauri.conf.json`, `R/lib.rs` | T12 | Documenter versions, identifiant stable retenu, `cargo build --release --locked --features tauri/custom-protocol` depuis `S/`, chemin du binaire, prérequis WebView2 et calcul SHA-256. Confirmer `tauri::is_dev() == false` sur le binaire et le démarrage sans outils de développement. Signaler l’absence de signature. | T14 |
| [ ] T14 · Revue de diffusion, 2 h | `docs/DECISIONS.md`, `SECURITY.md` | T12 | Recontrôler conditions applicables, mentions, licences des dépendances et ressources, nom sans marque, canal privé de sécurité. Inscrire les réserves et bloquer la diffusion en cas de droit incertain non résolu. | T13 |
| [ ] T15 · Recette de préversion, 4 h | `docs/tests/windows.md`, `docs/LIVRAISON.md`, `README.md`, `CHANGELOG.md` | T13, T14 | Partir d’un checkout propre, vérifier CI, empreinte et exécutable sans profil préalable. Exécuter la recette commune. Indiquer version, limites et décision de diffusion. Ne pas publier ni signer automatiquement. | — |

### J4 · Validation des autres systèmes

| Tâche et plafond | Fichiers à créer ou toucher | Dépendances | Critère d’acceptation vérifiable | Parallèle |
| --- | --- | --- | --- | --- |
| [ ] T16 · Mac réel, 4 h | `docs/tests/macos.md` | T15, Mac disponible | Exécuter la recette commune sur WKWebView. Noter macOS, architecture, retour après relance, permissions, centre de contrôle et touches. Sans poste réel, garder la case ouverte. | T17 |
| [ ] T17 · Linux réel, 4 h | `docs/tests/linux.md` | T15, bureau Linux disponible | Exécuter la recette commune sur WebKitGTK. Noter distribution, WebKitGTK, GStreamer, session D-Bus et lecteur MPRIS visible ou absent. Sans poste réel, garder la case ouverte. | T16 |
| [ ] T18 · État de compatibilité, 1 h | `README.md`, `docs/DECISIONS.md` | T16, T17 | Distinguer compilation, connexion, lecture et contrôles pour chaque OS. Toute adaptation nécessaire devient une nouvelle tâche ciblant `platform/` avant publication sur cet OS. | — |

### Règle de clôture

Pour chaque tâche, fournir les commandes et sorties décrites dans [CONTRIBUTING.md](../CONTRIBUTING.md), les preuves manuelles expurgées et l’avis du reviewer. Corriger les défauts sérieux, puis intégrer et cocher la ligne. Les tests de CI restent hors ligne vis-à-vis du service. Aucun compte de test, identifiant ou contenu du catalogue dans le dépôt ou les secrets de CI.
