# Décisions d’architecture

Revue documentaire du 23 décembre 2026. Aucune mesure sur poste réel. Les sources décrivent un produit, une règle ou un incident à une date donnée. Le [protocole J0](PLAN.md#prototype) et la [fiche d’essai](ESSAI.md) déterminent ce qui fonctionne pour notre version.

<a id="connexion"></a>

## D01 · Vérifier la connexion avant de développer le lecteur

**Décision.** Le prototype évalue le parcours proposé par le site avec un profil neuf. Ne promettre ni connexion ni reprise de session avant le test. En cas de refus, s’arrêter et documenter le résultat. Un mode invité serait un changement de périmètre.

[Google, navigateurs compatibles](https://support.google.com/accounts/answer/7675428?hl=fr&co=GENIE.Platform%3DDesktop) précise que les navigateurs intégrés peuvent être refusés. Les [règles OAuth de Google](https://developers.google.com/identity/protocols/oauth2/policies) interdisent au développeur de diriger une demande d’autorisation OAuth vers un navigateur intégré qu’il contrôle. Ces deux éléments couvrent des situations distinctes. Notre application n’est pas cliente OAuth. Elle ne fabrique aucune demande ni redirection de connexion.

| Moteur [utilisé par Tauri 2](https://v2.tauri.app/reference/webview-versions/) | Éléments vérifiés | Ce qui reste à établir |
| --- | --- | --- |
| Windows · WebView2 | [Microsoft cite explicitement WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#google-authentication) parmi les vues où Google a désactivé l’authentification. | Le bouton du site aboutit-il aujourd’hui au retour connecté sur ce poste, puis après relance ? Risque élevé. |
| macOS · WKWebView | La politique générale de Google s’applique aux navigateurs intégrés. Une WKWebView a son propre [magasin de données web](https://developer.apple.com/documentation/webkit/wkwebsitedatastore). | Aucune garantie déduite d’un succès dans Safari. Vérifier consentement, second facteur, retour et relance. |
| Linux · WebKitGTK | Même risque de refus par Google. Tauri s’appuie sur le moteur de la distribution. | Tester la version installée et la session graphique. La réussite dans Firefox ou Chromium sert seulement de témoin. |

**Options écartées.** Un [flux OAuth pour application installée](https://developers.google.com/identity/protocols/oauth2/native-app) dans le navigateur système donne des autorisations au client enregistré. Il ne connecte pas automatiquement le site dans un autre magasin de navigation. Aucun transfert de cookie, reprise de profil Chrome, modification d’agent utilisateur ou contournement de contrôle. Le navigateur ou la PWA restent utilisables de manière indépendante si le produit doit changer de direction.

## D02 · Prendre YTMDesktop comme référence de comportement

Lecture de la [version 2.1.0](https://github.com/ytmdesktop/ytmdesktop/releases/tag/v2.1.0) au commit `eb7c5d997e0060ff70a41a2f19928a76b397d424`. Cette application Electron démontre qu’un lecteur dédié peut fonctionner dans certaines configurations. Le moteur, les correctifs et les décisions de Google peuvent varier.

| Observation dans YTMDesktop | Transposition retenue |
| --- | --- |
| [Vue du site et gestion de session](https://github.com/ytmdesktop/ytmdesktop/blob/v2.1.0/src/main/services/ytmviewmanager/index.ts#L98-L183) avec isolation de contexte, sandbox et partitions persistantes distinctes | Séparer la vue du site des fonctions de l’hôte. Laisser le moteur gérer les données de navigation et tester le démarrage à froid sur profil propre puis existant. |
| [Navigation et redirections](https://github.com/ytmdesktop/ytmdesktop/blob/v2.1.0/src/main/services/ytmviewmanager/index.ts#L343-L370) et [nouvelles fenêtres](https://github.com/ytmdesktop/ytmdesktop/blob/v2.1.0/src/main/services/ytmviewmanager/index.ts#L454-L462) traitées séparément | Vérifier les hôtes de consentement et les retours de connexion. Comparer les origines exactes. Écarter les redirections de connexion construites à la main et la journalisation d’URL entières. |
| [Préchargement limité à l’hôte musical](https://github.com/ytmdesktop/ytmdesktop/blob/v2.1.0/src/renderer/ytmview/preload.ts#L10-L16) et [service multimédia renforcé](https://github.com/ytmdesktop/ytmdesktop/blob/v2.1.0/src/main/integrations/enhanced-media-service/index.ts#L220-L246) qui désactive le service Chromium lorsqu’il prend la main | Préserver le principe d’un seul gestionnaire. Commencer sans injection, sans commutateur Chromium et sans reprendre le module natif Electron. |

Deux signalements motivent des tests distincts. [#1790](https://github.com/ytmdesktop/ytmdesktop/issues/1790) décrit un bouton de connexion sans effet sous Windows. [#1830](https://github.com/ytmdesktop/ytmdesktop/issues/1830) décrit une session qui fonctionne puis se bloque au redémarrage sur un poste. Ce sont des cas rapportés, sans conclusion générale sur la version actuelle ni sur la cause.

Autres comparaisons : [blklts/youtube-music-desktop](https://github.com/blklts/youtube-music-desktop) illustre la possibilité de charger directement le site sous Tauri et le coût d’une dépendance au DOM. On garde le chargement direct, on écarte collecte d’historique et scripts de pilotage. [Pear Desktop](https://github.com/pear-devs/pear-desktop#build-your-own-plugins) sépare des extensions dans Electron. Retenir la séparation des responsabilités, sans donner aux extensions le contrôle de la fenêtre. Aucune dépendance à ces projets.

## D03 · Limiter le produit aux fonctions du site

Les [conditions YouTube, version destinée à la France](https://www.youtube.com/static?template=terms&gl=FR), notamment *Permissions and Restrictions*, encadrent l’écoute personnelle non commerciale, l’emploi du service tel qu’il est proposé, les modifications, l’accès automatisé et les interférences avec ses protections. Des exceptions peuvent dépendre de l’autorisation reçue et du droit applicable. Vérifier les [conditions en vigueur dans la région de diffusion](https://www.youtube.com/t/terms) avant publication.

Le texte ne fournit pas d’autorisation explicite identifiée pour distribuer ce conteneur. Le lecteur intégrable prévu par YouTube et une application qui affiche le site complet sont deux cas distincts. Une application libre et gratuite peut encore rencontrer un refus d’accès, une restriction de compte ou une demande de retrait. Cette analyse de risque ne vaut pas avis juridique.

**Conséquences.** Afficher le site intact, avec ses publicités et contrôles d’accès. Pas de client d’API privée, automatisation du site, collecte du DOM, téléchargement, extraction, relais de flux ou accès indu à Premium. Tests du service uniquement manuels. Les tests automatisés emploient des fixtures locales. Avant diffusion, réexaminer les conditions, l’usage des marques et les droits des tiers. En cas de doute matériel, suspendre la diffusion jusqu’à clarification ou autorisation.

## D04 · Garder la lecture dans le moteur système

Tauri 2 et Rust répondent à la cible Windows et permettent d’isoler les écarts des autres postes. Electron embarquerait un autre moteur et changerait la pile demandée. Un décodeur Rust nécessiterait un accès aux médias incompatible avec le périmètre.

Le décodage audio, l’autorisation de lecture automatique et l’accès à une clé sont trois questions différentes. Les [Encrypted Media Extensions](https://www.w3.org/TR/encrypted-media/) définissent une interface. La présence de cette interface ne garantit ni module de déchiffrement compatible, ni licence, ni droit de lecture. Rien ici ne permet d’affirmer que chaque titre exige un DRM.

| Cible | Faits et limites | Essai nécessaire |
| --- | --- | --- |
| WebView2 Evergreen | [Microsoft distingue codecs et DRM dans Edge](https://learn.microsoft.com/en-us/troubleshoot/microsoft-edge/development/video-playback-issues). [Un incident WebView2 sur PlayReady](https://github.com/MicrosoftEdge/WebView2Feedback/issues/4632) concerne un runtime fixe. Aucune de ces références ne garantit Widevine ou PlayReady pour notre fenêtre. | Comparer au navigateur, son audible après clic, changement de titre, éventuel contenu réservé déjà autorisé. Relever la version du runtime. |
| WKWebView | [WebKit décrit le geste de lecture](https://developer.apple.com/documentation/webkit/wkwebviewconfiguration/mediatypesrequiringuseractionforplayback). [FairPlay Streaming](https://developer.apple.com/streaming/fps/) couvre HLS sur les plateformes Apple. Cela ne démontre ni les formats servis à cette vue ni leur compatibilité. | Déclencher manuellement, comparer à Safari, vérifier la sortie audio et le retour après réduction de fenêtre. |
| WebKitGTK | [Le moteur utilise GStreamer](https://webkitgtk.org/). Les codecs disponibles dépendent des paquets. [La propriété EME](https://webkitgtk.org/reference/webkit2gtk/stable/property.Settings.enable-encrypted-media.html) dépend de la compilation de WebKit et sa valeur documentée par défaut est fausse. | Documenter versions, paquets et bureau. Comparer les titres accessibles avec le navigateur témoin sans forcer une fonctionnalité du moteur. |

Ne pas fournir de CDM, désactiver une protection ou modifier une licence de contenu. En cas d’échec, consigner le périmètre réellement lisible ou renoncer à la cible.

## D05 · Aucune commande distante

[Les capabilities Tauri 2](https://v2.tauri.app/security/capabilities/) peuvent se cumuler. Les commandes applicatives enregistrées méritent une attention particulière car elles sont par défaut disponibles aux fenêtres de l’application. Linux ne distingue pas toujours une trame intégrée de la fenêtre pour les appels IPC. L’absence de toute commande applicative et de tout droit distant est le choix le plus facile à vérifier. Les menus, les erreurs et les confirmations restent natifs.

Pour le comportement attendu, voir [WebviewWindowBuilder 2.13.1](https://docs.rs/tauri/2.13.1/tauri/webview/struct.WebviewWindowBuilder.html), [les types de permissions](https://docs.rs/tauri/2.13.1/tauri/webview/enum.PermissionKind.html) et [les réponses du moteur](https://docs.rs/tauri/2.13.1/tauri/webview/enum.PermissionResponse.html). La réponse par défaut peut signifier refus sur Linux. Les rappels ne couvrent pas forcément les autorisations déjà enregistrées ou toutes les particularités d’un moteur. Tester sur profil neuf et existant. Ne pas assouplir les protections pour obtenir la lecture.

Utiliser le [plugin officiel d’instance unique](https://v2.tauri.app/plugin/single-instance/) en premier et le [plugin opener depuis Rust](https://v2.tauri.app/plugin/opener/) avec [l’interception JS désactivée](https://docs.rs/tauri-plugin-opener/latest/tauri_plugin_opener/struct.Builder.html#method.open_js_links_on_click). Refuser les URL arbitraires. Pas de plugin de raccourcis globaux, d’historique de fenêtre ou de mise à jour dans ce périmètre.

## D06 · Laisser le moteur piloter les touches en premier

[Media Session](https://developer.mozilla.org/en-US/docs/Web/API/Media_Session_API) permet à un site d’annoncer des métadonnées et des actions au système. Une vue intégrée ne les relaie pas nécessairement. Vérifier la file, les quatre commandes, l’état, l’artiste, le titre et la pochette sur une vraie session de bureau. Mesurer aussi la fermeture et les doubles actions.

| OS | Si l’intégration du moteur est insuffisante, piste à réévaluer | Contrainte |
| --- | --- | --- |
| Windows | [SMTC pour application de bureau](https://learn.microsoft.com/en-us/windows/win32/api/systemmediatransportcontrolsinterop/nf-systemmediatransportcontrolsinterop-isystemmediatransportcontrolsinterop-getforwindow) | Fenêtre principale du processus et durée de vie du HWND. Renvoyer les actions vers la boucle de l’interface. |
| macOS | [MPNowPlayingInfoCenter](https://developer.apple.com/documentation/mediaplayer/mpnowplayinginfocenter) et [MPRemoteCommandCenter](https://developer.apple.com/documentation/mediaplayer/mpremotecommandcenter) | Publier l’état et enregistrer les commandes sur le cycle de vie de l’application. Retirer les gestionnaires à l’arrêt. |
| Linux | [MPRIS, interface Player](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) | Bus D-Bus de session et bureau consommateur requis. Vérifier qu’un seul lecteur apparaît. |

**Alternative différée.** [souvlaki](https://github.com/Sinono3/souvlaki) est sous MIT. La [liste publiée](https://docs.rs/crate/souvlaki/latest) consultée indique 0.8.3 le 24 juin 2025, après 0.8.2 en mars 2025. Ce rythme ne permet pas de présumer une maintenance active. Vérifier commits, correctifs ouverts, compatibilité Rust, dépendances et avis de sécurité à la date d’adoption. Son abstraction laisse à gérer le HWND sous Windows, la boucle d’événements macOS et D-Bus sous Linux. Elle n’apporte pas la connaissance de l’état du site ni une voie de pilotage autorisée. Aucune adoption en J0–J4. Une solution native ultérieure doit d’abord démontrer qu’elle peut éviter une double session et justifier chaque message.

## D07 · Vérifier les trois systèmes, livrer Windows en premier

La [matrice GitHub Actions](../.github/workflows/ci.yml) utilise les [environnements hébergés](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) Windows 2025, macOS 15 et Ubuntu 24.04. Elle se limite à la lecture du dépôt, fixe [checkout](https://github.com/actions/checkout/releases/tag/v7.0.1) par empreinte de commit et ne publie aucun artefact. Un projet incomplet sous `src-tauri/` provoque un échec. La dérogation initiale pour dépôt documentaire disparaît dans T01.

Pour construire directement avec Cargo, activer explicitement la fonctionnalité [`tauri/custom-protocol`](https://docs.rs/tauri/2.13.1/src/tauri/lib.rs.html#33-34). Elle sélectionne le mode production de Tauri. Le profil `--release` règle les options de compilation de Rust.

Une compilation et des tests unitaires verts ne prouvent rien sur l’authentification, les codecs présents chez un utilisateur ou les touches d’un clavier. Les essais manuels datés gouvernent les annonces de compatibilité. Un installateur et une mise à jour automatique ajouteraient des décisions de signature et de distribution prématurées.

## D08 · Licence et identité

**MIT** pour le code et la documentation originaux. Cette licence courte permet contributions, forks et redistribution avec conservation de la notice. Elle laisse possibles des dérivés propriétaires. La GPLv3 a été écartée pour éviter d’imposer le copyleft aux dérivés, Apache-2.0 pour privilégier une notice plus simple malgré sa clause de brevets explicite. Voir [LICENSE](../LICENSE). Les conditions des dépendances restent applicables.

La référence [YTMDesktop est sous GPLv3](https://github.com/ytmdesktop/ytmdesktop/blob/v2.1.0/LICENSE). S’inspirer de ses comportements et de ses tests. Écrire indépendamment les implémentations, sans reprise de code ni d’actifs sous MIT. Aucun droit sur les contenus, marques ou logos tiers ne découle de notre licence.

**Trois propositions** — **Rivonde**, **Sillune**, **Ondelier**. RMusic reste le nom de travail du dossier jusqu’au choix du responsable. Ni disponibilité juridique, ni disponibilité sur GitHub n’ont été vérifiées. Vérifier avant T13, puis choisir un identifiant d’application stable et une icône originale sans marque du service.

<a id="d09"></a>

## D09 · Confirmer la navigation principale sous Windows

**Décision du 23 décembre 2026.** Reprise de T01 autorisée selon le [protocole révisé](PLAN.md#architecture). Le constat de Sol et du reviewer est confirmé. Dans Wry 0.58.2, la fin de navigation est transmise avec l’URL courante, sans résultat ni identifiant. Relire deux fois cette URL peut confirmer à tort une navigation encore en cours. Voir [l’inspection des sources](ESSAI.md) et les [séquences WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events#navigation-ids).

Utiliser les événements principaux de WebView2 pour associer départ, redirections et fin. Conserver le filtre Tauri avant construction. L’amorçage inerte permet l’installation native avant la première requête distante. L’adaptateur doit préserver une annulation déjà décidée et ne jamais réautoriser une destination refusée. Les lectures de source restent transitoires, sans trace ni conservation de chemin ou de paramètres. Voir les [résultats de navigation](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2navigationcompletedeventargs).

Limiter les dépendances natives directes à la cible Windows. Vérifier la version de `webview2-com` utilisée par Tauri avec `cargo tree --target x86_64-pc-windows-msvc`, aligner les versions et verrouiller la série mineure de Tauri utilisée pour `with_webview`. Documenter les invariants de chaque bloc `unsafe`. Le reste du lecteur utilise un contrat commun d’installation du suivi, distinct de `MediaBackend`. Aucun droit IPC ajouté. Sur macOS et Linux, conserver le mode invité tant qu’un suivi équivalent n’a pas été qualifié. En J4, marquer la connexion non testée sur ces moteurs et laisser ouverte toute validation qui en dépend.

Wry 0.58.2 documente `MediaKeySystemAccess` sur Android. Sous Windows, conserver le refus des permissions inconnues. Mesurer la lecture en T02 sans attribuer automatiquement un échec au DRM. La vérification de l’origine ne préjuge pas de l’acceptation de la connexion par Google.

Le filtre de navigation principal ne couvre pas les lancements de schémas externes demandés par une sous-trame. L’adaptateur Windows annule aussi ces demandes via [`LaunchingExternalUriScheme`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_18#add_launchingexternalurischeme). Toute impossibilité d’installation interrompt le démarrage.

<a id="d10"></a>

## D10 · Refus d’une redirection principale

**Reprise de T01 autorisée.** Le filtre doit empêcher une origine refusée de devenir le document principal, même brièvement, d’y exécuter son contenu ou d’obtenir un titre confirmé. La liste des hôtes de D09 reste applicable. La garantie porte sur la navigation principale. Elle ne garantit aucune isolation réseau.

Microsoft précise qu’un GET peut partir pendant le traitement de `NavigationStarting`. L’annulation conserve le document courant et produit `NavigationCompleted` avec `OPERATION_CANCELED`. Une destination peut donc recevoir des données avant la décision. Le banc précédent pouvait échouer malgré un refus effectif. Un titre neutre seul ne prouve pas davantage ce refus. Voir [Cancel](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2navigationstartingeventargs#get_cancel) et [l’ordre des événements](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events).

Écarter l’interception avant émission via `WebResourceRequested` en J0. Elle élargirait le périmètre au contrôle du trafic sans être nécessaire pour vérifier le document actif. Conserver les deux filtres et appliquer le [banc de refus](PLAN.md#refus-t01). Les observations supplémentaires sont réservées au test local.
