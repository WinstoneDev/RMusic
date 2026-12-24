# RMusic · Plan de réalisation

> **Mise à jour (24 décembre 2026).** Les passages de ce plan sur YouTube Data API, OAuth et le lecteur officiel intégré sont remplacés par [D24](DECISIONS.md#d24) (lecture) et [D25](DECISIONS.md#d25) (catalogue sans compte).

**Décision produit [D13](DECISIONS.md#d13).** Rechercher de la musique, écouter dans RMusic et retrouver ses playlists YouTube Music depuis une interface originale. Aucune bibliothèque de fichiers locaux. J0 terminé. J1 (T03, T04a, T04, T05) favorable selon [D18](DECISIONS.md#d18), sous réserve de confirmation finale du responsable pour ouvrir J2. Le prototype J0 reste isolé, sans nouvelle tentative de connexion intégrée.

## Parcours cible

Ouvrir RMusic sur une barre de recherche et « Mes playlists ». Chercher un morceau ou un artiste, comparer les résultats attribués à YouTube puis lancer un titre sans quitter la fenêtre. Afficher le lecteur officiel visible au centre, la file à droite et les playlists à gauche. Sur petit écran, replier la file avant de réduire le lecteur. Dans une playlist, sélectionner un titre, préparer le suivant ou réordonner la file temporaire au clavier. Garder la playlist originale intacte. Offrir un mode de préparation de séance avec groupes de titres et notes temporaires propres à RMusic. Conserver uniquement les préférences d’affichage.

Le but est l’usage musical de YouTube Music. La voie officielle à tester fournit des résultats **YouTube** et des playlists du compte YouTube. Mesurer les écarts avant de choisir cette voie. Aucune promesse de catalogue identique, d’abonnement transféré ou d’accès aux favoris, mix, imports, abonnements et listes de tiers. Pas de modification de playlist, écoute hors ligne, extraction, égaliseur sur le flux, mode audio seul, lecteur masqué ou lecture réduite. Aucune substitution par des MP3 ou un lien externe en cas d’échec.

## Architecture conditionnelle après J1

- Rust et Tauri 2 sous src-tauri/. Vue locale studio avec HTML, CSS et modules JS embarqués sous ui/. Données traitées comme texte. Seule studio peut appeler les commandes ci-dessous. Vérifier origine principale, vue, permissions explicites et refus depuis une sous-trame. Désactiver les commandes si l’isolation est invérifiable. Pas de permission générique, de scripts tiers dans studio, de navigation distante ou d’accès à des fichiers arbitraires. Séparer complètement le profil de J0.
- Vue distincte player sans capability, sans commande Rust ni flux inverse. Charger le lecteur officiel /embed/ sur www.youtube.com pour un identifiant validé, via navigation native construite par Rust. Pas de JS injecté ni d’API privée. Contrôles de lecture, progression, publicité et volume officiels intacts. File RMusic manuelle, sans déduction de fin de piste. Détruire le lecteur avant remplacement, masquage, réduction ou fermeture. Vérifier l’identification réelle de l’application, les liens obligatoires et la visibilité sur chaque OS. Bloquer la livraison si une vue masquée continue à jouer. Aucun son automatique.
- R/api.rs utilise seulement YouTube Data API v3 en HTTPS, sans redirection. search.list (type video, videoEmbeddable true, videoSyndicated true, requête musicale), playlists.list (mine true), playlistItems.list (playlistId). Paginer à la demande, conserver ordre et doublons. Ne pas filtrer silencieusement les indisponibles. Aucun appel par frappe. Invalider les réponses tardives après changement de recherche ou de compte. Pas de clé partagée dans le binaire. Pour le banc, projet Google Cloud de test et quota vérifié, appels via APIs Explorer. Pour le produit, appels autorisés après connexion.
- R/auth.rs à partir de T06 après T05 favorable. Accord du responsable consigné dans [AGENTS.md](../AGENTS.md) et [D14](DECISIONS.md#d14). OAuth Desktop dans le navigateur système, PKCE S256, state aléatoire à usage unique, écoute temporaire sur 127.0.0.1 et port dynamique, validation du retour puis fermeture à succès, erreur, annulation ou expiration. Portée youtube.readonly seule. Jeton d’accès applicatif en mémoire Rust seulement, aucune persistance ni utilisation de jeton de renouvellement. Libérer le jeton à la déconnexion, au changement de compte, à la fermeture ou à l’expiration. Session expirée → nouvelle autorisation. Déconnexion locale immédiate, purger données et lecteur, indiquer comment révoquer l’accès Google. Aucun cookie, jeton du site, secret ou identifiant dans les logs, le dépôt, la page ou les tests. L’autorisation de lecture des données ne connecte pas le lecteur intégré.
- Code OS exclusivement dans R/platform/. Tests Rust sous S/tests/, tests UI sous ui/tests/. CI hors service réel. Avant diffusion vérifier quotas, consentement, confidentialité, révocation, exigences de vérification Google et valeur ajoutée indépendante de RMusic.

### Contrat exhaustif proposé

Chaque appel studio → Rust reçoit une réponse unique succès ou erreur. Aucun événement spontané. Aucune commande depuis player ou J0, aucun message vers ces pages. La navigation native du lecteur ne transporte que l’identifiant public de vidéo. Pas de pont entre vues.

| Commande | Entrée | Succès |
| --- | --- | --- |
| connect | vide | connected |
| disconnect | vide | disconnected |
| search | query, cursor facultatif | page de pistes |
| playlists | cursor facultatif | page de listes |
| tracks | playlistRef, cursor facultatif | page de pistes |
| select | trackRef | opened (vue créée, lecture non confirmée) |
| close_player | vide | closed |

Page = items (0 à 50), next (curseur ou null). Liste = playlistRef, title. Piste = trackRef, title, channel, availability (candidate ou unavailable). Références et curseurs opaques créés en mémoire par Rust, liés à la session et à la requête, 128 caractères ASCII maximum. Refuser toute référence inconnue, tout champ inattendu ou requête vide ou supérieure à 200 caractères. Titres et chaînes bornés à 512 caractères. Erreurs fermées invalid, canceled, signed_out, offline, quota, unavailable, player ou internal. Aucune URL libre, donnée OAuth ou réponse brute. L’interface ignore les réponses obsolètes.

## Ordre de travail pour Sol

Lire [AGENTS.md](../AGENTS.md), les [décisions](DECISIONS.md) et [CONTRIBUTING.md](../CONTRIBUTING.md). Lire les guides correspondant aux fichiers. Traiter le premier jalon ouvert dont les prérequis sont satisfaits. Ne jamais interpréter une case de test cochée comme une autorisation de poursuivre en cas de verdict négatif. Après deux échecs sur un même problème ou une hypothèse infirmée, arrêter cette tâche, noter la preuve expurgée et la question pour l’architecte.

Chaque ligne correspond à **une branche et une petite PR** avec ses tests et relecture. Durées maximales par personne, contrôles inclus, hors attente de la CI et des validations humaines. Si une tâche doit dépasser quatre heures, la scinder avant de continuer. `S/` désigne `src-tauri/`, `R/` désigne `src-tauri/src/`, accolades = fichiers distincts. Les chemins de la colonne fichiers sont relatifs à la racine.

Le coordinateur seul met à jour `docs/PLAN.md` et, si nécessaire, `CHANGELOG.md` à l’intégration de chaque tâche. Les agents ne modifient jamais ces deux fichiers en parallèle. Respecter trois agents maximum et des fichiers disjoints. Un tiret signifie travail séquentiel. Les numéros de la dernière colonne indiquent les seules tâches qu’on peut lancer en même temps, une fois leurs dépendances satisfaites.

### J0 · Décision de faisabilité Windows

| Tâche et plafond | Fichiers à créer ou toucher | Dépendances | Critère d’acceptation vérifiable | Parallèle |
| --- | --- | --- | --- | --- |
| [x] T01 · Fenêtre d’essai, 4 h | `S/{Cargo.toml,Cargo.lock,build.rs,tauri.conf.json,deny.toml,icons/icon.ico,icons/icon.png}`, `R/{main,lib,window,navigation}.rs`, `R/platform/{mod,windows}.rs`, `S/tests/{navigation,webview}.rs`, `docs/ESSAI.md`, `.github/workflows/ci.yml` | Aucune | `cargo run --locked` depuis `S/` ouvre une seule vue distante. Hôte actif lisible dans un titre natif contrôlé par Rust. Tester hôte légitime, faux suffixe, HTTP, popup et téléchargement. Exécuter le banc minimal ci-dessous et consigner les résultats avant T02. Aucun droit distant. Remplacer le mode documentaire de CI par l’obligation du manifeste et du verrou. | — |
| [x] T02 · Essai humain, 4 h | `docs/ESSAI.md` | T01, poste Windows et testeur | Remplir la fiche, noter les échecs et le verdict selon J0. Une case non testée ne compte jamais comme réussite. Arrêt obligatoire à la fin de la journée. | — |

### J1 · Faisabilité du catalogue et de la lecture Windows

Feu vert reçu. Prévoir jusqu’à 12 h de travail séquentiel, hors validations humaines. Reprendre les références T03 sur le même poste. Les identifiants de vidéos restent en mémoire, hors fichiers, journaux et arguments. Suivre la [grille J1](ESSAI.md#t04). Un essai impossible reste indéterminé.

| Tâche et plafond | Fichiers | Dépendances | Acceptation | Parallèle |
| --- | --- | --- | --- | --- |
| [x] T03 · Catalogue et playlists, 3 h | docs/ESSAI.md | T02, testeur et APIs Explorer officiel | Suivre la grille J1. Rechercher trois titres connus et comparer deux listes possédées dont une privée, l’ordre et la pagination. Relever séparément une liste enregistrée. Aucune donnée brute. | — |
| [x] T04a · Identité Windows, 4 h | packaging/windows/test/{AppxManifest.xml,Assets/}, S/{Cargo.toml,Cargo.lock}, R/{lib.rs,platform/windows.rs}, S/tests/identity.rs, docs/tests/player.md, docs/ESSAI.md | T02, Windows 11 du testeur, SDK Windows et WebView2, D15 révisée | Réutiliser le MSIX signé vérifié. Après accord, installer dans la session courante avec profil WebView2 dédié. Lancer le banc local inerte via Windows et vérifier l’identité effective. Tester le refus hors paquet et sur identité factice divergente. Consigner installation, contrôle et retrait selon la [recette](tests/player.md). | — |
| [x] T04 · Lecture Windows, 4 h | S/{Cargo.toml,Cargo.lock,tauri.conf.json}, R/{lib,player,bin/player,platform/mod,platform/windows,platform/windows/player,platform/windows/player/tests}.rs, ui/index.html, S/tests/player.rs, packaging/windows/test/AppxManifest.player.xml, docs/tests/player.md, docs/ESSAI.md | T03, T04a validée | Avant signature, qualifier le retrait ciblé [D17](DECISIONS.md#d17) avec les deux ports et réussir le [témoin D16](tests/player.md#redirection-t04) sur la portée du Referer, le refus du document redirigé et la réduction. Puis emballer, signer et installer selon D15 après accord pour l’installation et la confiance temporaire. Revérifier identité et Referer, profil dédié sans OAuth ni IPC distant. Deux vidéos de T03 dont une de playlist, 60 s chacune, pause/reprise et fermeture. Vérifier taille, réduction, liens, erreurs 101/150/153 si observées. Retirer les ajouts de la séance. | — |
| [x] T05 · Décision, 1 h | docs/{ESSAI,DECISIONS}.md | T03, T04 | Vérifier le recoupement des titres lus et recherchés, dont un de playlist. Consigner écarts, conformité et décision du responsable. Arrêter avant J2 si la couverture ou la conformité reste incertaine. L’accord OAuth D14 est acquis. | — |

### J2 · Accès en lecture seule

| Tâche et plafond | Fichiers | Dépendances | Acceptation | Parallèle |
| --- | --- | --- | --- | --- |
| [x] T06 · Autorisation, 4 h | S/{Cargo.toml,Cargo.lock}, R/{lib,auth}.rs, S/tests/auth.rs | T05 favorable, D14 | Serveur factice, état invalide, retour rejoué, expiration, abandon et arrêt du port testés. Avec un jeton factice, vérifier la portée exacte, le rejet des droits élargis, la purge en fin de session et l’absence de persistance, de renouvellement et de fuite dans les journaux. | T07 |
| [x] T07 · Interface, 4 h | ui/{index.html,styles.css,app.js}, ui/tests/layout.html | T05 favorable | Données fictives, clavier, focus, états vide et erreur, lecteur réservé visible à 800 × 600 et 1440 × 900. | T06 |
| [x] T08 · API, 4 h | R/{lib,api}.rs, S/tests/api.rs | T06 | Trois méthodes avec réponses fictives, ordre, pagination, erreurs de quota et session expirée vérifiés. | T09 |
| [x] T09 · File de séance, 3 h | ui/queue.js, ui/tests/queue.html | T07 | Déplacer, regrouper, annoter et retirer des entrées en mémoire sans modifier la source, préserver les doublons. | T08 |
| [x] T10 · Isolation, 4 h | R/{lib,commands,player}.rs, S/{build.rs,tauri.conf.json,capabilities/studio.json,permissions/studio.toml,tests/ipc.rs} | T07, T08 | Tester les sept commandes, rejet des origines distantes et sous-trames, références périmées, URL injectée et accès après déconnexion. Vérifier qu’aucune réponse IPC ne contient le jeton factice. | — |

### J3 · Parcours Windows

| Tâche et plafond | Fichiers | Dépendances | Acceptation | Parallèle |
| --- | --- | --- | --- | --- |
| [x] T11 · Recherche et compte, 4 h | ui/{app,client}.js, ui/tests/search.html | T10 | Connexion et recherche explicites, sélection sans sortie de RMusic, erreur et déconnexion traitées, aucun résultat tardif affiché. | — |
| [x] T12 · Playlists, 4 h | ui/{app,playlists,queue}.js, ui/tests/playlists.html | T09, T11 | Ouvrir une liste paginée, préparer la file et passer manuellement au suivant. Une piste indisponible reste signalée. Purge complète à la déconnexion. | — |
| [x] T13 · Recette, 4 h | docs/ESSAI.md, S/tests/player.rs | T12 | Rejouer J1 dans le produit, tester annulation, réduction, redimensionnement, session expirée et fermeture. Aucun double son ni privilège distant. | — |
| [x] T14 · Diffusion, 4 h | README.md, SECURITY.md, docs/confidentialite.md, .github/workflows/ci.yml | T13 | Vérifier exigences Google, révocation, quotas, confidentialité, CI trois OS et binaire sans secret. Suspendre toute publication tant que la revue reste ouverte. | — |

La recette humaine T13 sous Windows reste à exécuter. Le transport HTTPS et le branchement des commandes Studio à OAuth Desktop et à l’API sont vérifiés hors ligne. La dernière branche doit démarrer le Studio local, activer sa capability fermée pour la seule fenêtre `studio` et intégrer la vue de lecture isolée. Préparer la configuration locale du client OAuth puis reprendre la grille T13 dans [ESSAI.md](ESSAI.md).

### J4 · Portabilité


| Tâche et plafond | Fichiers | Dépendances | Acceptation | Parallèle |
| --- | --- | --- | --- | --- |
| [ ] T15 · macOS, 4 h | docs/tests/macos.md, R/platform/macos.rs | T13, Mac | Rejouer T13 sous WKWebView, consigner identité, lecture, fermeture et limites. | T16 |
| [ ] T16 · Linux, 4 h | docs/tests/linux.md, R/platform/linux.rs | T13, Linux | Rejouer T13 sous WebKitGTK, consigner identité, codecs, lecture et limites. | T15 |

## Annexe · Protocole historique J0 uniquement

Les autorisations de passer à J1 ci-dessous concernent l’ancien conteneur et sont remplacées par D13. Conserver le banc de sécurité pour le prototype.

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
| Invité seul envisageable | Deux lectures et relance invité réussies, compte refusé ou non validé | Suspendre J1. Reprendre uniquement si le responsable accepte explicitement le mode invité, sans promesse de bibliothèque. Désactiver alors les routes de connexion. |
| Arrêt | Aucun parcours acceptable ne lit les deux titres malgré un témoin positif, ou obligation de contourner une restriction | Ne pas construire le reste. Proposer le site dans le navigateur ou sa PWA comme changement de produit. |
| Indéterminé | Témoin défaillant, filtre local en cause, environnement incomplet ou test incomplet sans parcours validé | Identifier le test manquant ou la règle à revoir. Aucune extension automatique de la liste de confiance. J1 reste suspendu. |

Si un parcours requiert un contenu non testé ou illisible, l’exclure explicitement du périmètre validé. Un échec des touches système seul est une limite à documenter. Une fuite de session, une commande distante accessible ou une navigation hors politique bloque tout passage au jalon suivant.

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

### Liste exhaustive des messages entre la page et Rust · prototype J0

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

1. Zéro commande applicative enregistrée, zéro capability pour `player` ou une origine distante. Supprimer les permissions d’exemple et vérifier tous les fichiers autochargés de `capabilities/`. Ne pas accorder `core:default`, accès aux fichiers, shell, presse-papiers, ouverture d’URL ou événements. Conserver la CSP du site intacte. La CSP Tauri des ressources locales ne protège pas ce site distant. Aucun contenu local actif dans le prototype.
2. Accepter uniquement des URL analysées, HTTPS, port effectif 443, sans identifiant ni mot de passe, hôte ASCII canonique exact. Pas de joker ni correspondance par sous-chaîne. Comparer chaque navigation et chaque redirection observable. Tester aussi les redirections réelles du moteur. Si une sortie de la liste échappe au contrôle, bloquer la livraison sur cet OS et isoler le correctif dans `platform/`. Ce filtre ne réécrit ni les sous-ressources ni les flux réseau du site.
3. Liste initiale fermée pour la vue principale, inspirée du parcours YTMDesktop. Tout écart est un résultat de test. Après amorçage, l’accueil est la seule adresse distante que l’hôte charge de sa propre initiative.

| Hôte exact | Chemin admis | Mode |
| --- | --- | --- |
| `music.youtube.com` | Tous | Les deux |
| `consent.youtube.com`, `consent.google.com` | Tous, consentement du site | Les deux |
| `accounts.google.com`, `accounts.youtube.com` | Parcours du site, tous chemins sur ces deux hôtes | Essai connecté et mode connecté uniquement |
| `www.youtube.com`, `youtube.com` | Exactement `/signin` ou `/signin_prompt` | Essai connecté et mode connecté uniquement |

4. Refuser toute autre destination sans ouverture externe.
5. Aucune lecture, copie, persistance applicative ou journalisation de cookies, jetons, formulaires, en-têtes ou URL de session. Seul le moteur gère son magasin de navigation. Ne pas pointer vers le profil personnel. Pas d’outils développeur en production. La fermeture détruit la fenêtre et termine le processus. En cas d’échec réseau, laisser l’erreur du moteur visible et permettre Accueil ou Quitter sans boucle de reconnexion.
**Banc minimal T01.** Dans `S/tests/navigation.rs`, simuler A puis B, fin tardive de A, succès de B, doublon, annulation, erreur de lecture de la source, origine discordante et redirection à identifiant constant. Dans `S/tests/webview.rs`, exécuter sur Windows un test graphique explicite avec les mêmes gestionnaires et un profil temporaire. Depuis `S/`, lancer `cargo test --locked --test webview -- --ignored --test-threads=1`. Utiliser une origine locale autorisée par le banc seul, une réponse retardée remplacée par une seconde navigation, une redirection interne, une redirection vers un port interdit et une réponse interrompue avant les en-têtes. Contrôler le titre natif durant chaque transition et après échec. Seule la fin valide courante affiche l’hôte. Vérifier aussi le refus de revenir à `about:blank`. Consigner les scénarios non reproduits. Toute ambiguïté bloque la saisie.

<a id="refus-t01"></a>

**Redirection refusée sous Windows (D10).** Remplacer l’assertion d’absence de trafic par les contrôles suivants dans `S/tests/webview.rs`.

1. Partir d’un document autorisé confirmé et stable. Avant la redirection, installer des observateurs natifs de test en lecture seule sur la vue principale. Servir en parallèle sur le second port une vraie réponse HTML 200 à `/trap`. Son script local demande `/executed` s’il s’exécute. Valider ce signal sur le port autorisé en contrôle positif, avec un compteur distinct et sans cache.
2. Distinguer connexion TCP, requête `GET /trap` et signal d’exécution. Classer uniquement la première ligne synthétique en mémoire, sans conserver de données brutes. Un GET seul est informatif. Accepter aussi l’absence de requête ou la fermeture anticipée de la connexion.
3. Exiger un `NavigationStarting` redirigé vers le port témoin avec annulation effective après les filtres, puis `NavigationCompleted` de même `NavigationId`, `IsSuccess=false` et `WebErrorStatus=OPERATION_CANCELED`. Attendre cet événement avec délai maximal, sans lancer une navigation concurrente qui pourrait elle-même provoquer l’annulation.
4. À chaque `SourceChanged` et `ContentLoading` principal, puis à la fin, vérifier que la source reste celle du document autorisé précédent. Exiger un titre neutre dès le départ et après annulation, et zéro signal d’exécution du témoin jusqu’à la fermeture du banc. Toute activation même transitoire, exécution, confirmation indue ou preuve manquante bloque T02. Consigner séparément les résultats dans [ESSAI.md](ESSAI.md).

### Règle de clôture

Pour chaque tâche, fournir les commandes et sorties décrites dans [CONTRIBUTING.md](../CONTRIBUTING.md), les preuves manuelles expurgées et l’avis du reviewer. Corriger les défauts sérieux, puis intégrer et cocher la ligne. Les tests de CI restent hors ligne vis-à-vis du service. Aucun compte de test, identifiant ou contenu du catalogue dans le dépôt ou les secrets de CI.
