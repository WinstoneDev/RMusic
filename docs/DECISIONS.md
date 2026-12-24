# Décisions d’architecture

Revue documentaire du 23 décembre 2026. Les mesures Windows ultérieures figurent dans ESSAI.md. D13 prime sur D12. D11 et D12 priment sur les choix initiaux. Les sources décrivent un produit, une règle ou un incident à une date donnée. Le [protocole J0](PLAN.md#prototype) et la [fiche d’essai](ESSAI.md) déterminent ce qui fonctionne pour notre version.

<a id="connexion"></a>

## D01 · Vérifier la connexion avant de développer le lecteur

**Décision.** Le prototype évalue le parcours proposé par le site avec un profil neuf. Ne promettre ni connexion ni reprise de session avant le test. En cas de refus, s’arrêter et documenter le résultat. Un mode invité serait un changement de périmètre.

[Google, navigateurs compatibles](https://support.google.com/accounts/answer/7675428?hl=fr&co=GENIE.Platform%3DDesktop) précise que les navigateurs intégrés peuvent être refusés. Les [règles OAuth de Google](https://developers.google.com/identity/protocols/oauth2/policies) interdisent au développeur de diriger une demande d’autorisation OAuth vers un navigateur intégré qu’il contrôle. Ces deux éléments couvrent des situations distinctes. Le prototype J0 ne fait pas office de client OAuth. Il ne fabrique aucune demande ni redirection de connexion.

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

<a id="d11"></a>

## D11 · Diagnostic du retour de connexion

Le titre neutre de D09 couvre plusieurs états. Garder ce titre et ses garanties. En construction de diagnostic explicitement activée sur Windows, permettre un indicateur natif séparé, uniquement en mémoire et effacé à la fermeture. Aucune télémétrie, console, trace disque, export, inspection réseau ou du DOM. Ne pas ajouter de collecte d’URL, hôte, chemin, en-tête, identifiant de compte, formulaire, cookie ou jeton. Garder uniquement l’état courant, un délai monotone et l’identifiant technique transitoire nécessaire à D09. Ne jamais afficher cet identifiant.

1. Observer la décision au point où RMusic refuse effectivement une navigation principale. Associer le refus à la navigation courante seulement si la corrélation est certaine. Un refus sans identifiant reste un signal séparé non attribué. Préserver toute annulation préexistante. Une popup refusée ne démontre rien sur le document principal.
2. Suivre les [événements WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events) avant le premier chargement. Un nouvel identifiant remplace le précédent. Une redirection de même identifiant conserve le délai. Ignorer fins et délais périmés. Conserver séparément le résultat de diagnostic quand D09 invalide une confirmation.
3. Sur [NavigationCompleted](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2navigationcompletedeventargs), classer un refus local corrélé comme « refus RMusic ». Sans cette preuve, une annulation reste « annulation non attribuée ». Pour les autres échecs signalés, indiquer « échec signalé par WebView2 » sans attribuer la cause au moteur. Une fin réussie exige toujours la vérification D09, sinon « origine non confirmée ».
4. Après 30 s sans fin correspondante, indiquer « navigation en attente ». Ce seuil diagnostique ne déclenche aucune action et une fin tardive courante reste recevable. En cas de succès confirmé, distinguer « accueil musical » (origine musicale uniquement) de « autre document autorisé ». Si l’écran reste figé après un succès, consigner « parcours inachevé » à la main. Aucun de ces états ne prouve une connexion ou un refus de Google.

Écarter le redémarrage automatique, qui masquerait l’échec et risquerait de couper une étape interactive. Garder les saisies suspendues jusqu’à validation du banc D11 (hors feuille de route) et décision explicite de reprise.

<a id="d12"></a>

## D12 · Proposition historique écartée par D13

**Orientation retenue** — RMusic possède son interface, sa file et ses réglages. D03, D04 et D06 décrivent désormais le prototype distant uniquement. D05 reste applicable. La source audio du MVP attend l’accord du responsable.

**Proposition** — fichiers choisis par l’utilisateur, lus localement par un élément audio relié à [Web Audio](https://developer.mozilla.org/en-US/docs/Web/API/AudioContext/createMediaElementSource) et aux [filtres Biquad](https://developer.mozilla.org/en-US/docs/Web/API/BiquadFilterNode). Cela permet un égaliseur mesurable, sans transfert de fichiers vers Rust. Les codecs et le comportement de la vue réduite doivent être qualifiés par OS. Réserver un moteur Rust à une décision ultérieure si la preuve audio échoue.

**YouTube Music** — conserver le prototype isolé pour la recherche. Proposer dans le produit un accès explicite au site dans le navigateur système, sans transfert de compte. Ce choix ne donne ni catalogue synchronisé ni lecture YouTube dans la file locale. Si l’intégration est indispensable, évaluer avant J1 une vue distincte avec [lecteur YouTube officiel visible](https://developers.google.com/youtube/iframe_api_reference), ses exigences d’identification et de visibilité, les limites de lecture et les droits associés. Cet outil ne garantit pas la bibliothèque YouTube Music. Les [règles des services API YouTube, III.I](https://developers.google.com/youtube/terms/developer-policies) excluent notamment la modification du son et le lecteur caché. Ne pas appliquer ces règles API comme un diagnostic du blocage du site en J0. Aucun accès au signal du site n’a été démontré. Écarter capture système, extraction, injection, API privée et réutilisation des sessions.

<a id="d13"></a>

## D13 · Rechercher, écouter et retrouver ses playlists

Le responsable exclut les fichiers locaux. D13 remplace D12. Les décisions antérieures incompatibles restent historiques. Les relances connectées de J0 ne fournissent aucune autorisation API. D11 reste hors du chemin produit.

[YouTube Music](https://support.google.com/youtubemusic/answer/7205933?hl=fr) décrit des playlists communes aux deux applications, avec filtrage musical. [search.list](https://developers.google.com/youtube/v3/docs/search/list) recherche sur YouTube. [playlists.list](https://developers.google.com/youtube/v3/docs/playlists/list) avec mine=true retourne les listes possédées. [playlistItems.list](https://developers.google.com/youtube/v3/docs/playlistItems/list) en détaille les éléments. Ne pas assimiler ces résultats à toute la bibliothèque Music. Écarter scraping, API internes et import de session.

Préserver le [lecteur officiel](https://developers.google.com/youtube/iframe_api_reference), ses contrôles et son attribution. Vérifier les [exigences minimales](https://developers.google.com/youtube/terms/required-minimum-functionality), dont identification par Referer selon la méthode documentée pour le bureau, zone de 200 × 200 minimum avec place pour les contrôles, aucune superposition. Viser 480 × 270 ou plus. Ne pas inventer d’identité. Une vue séparée évite un script tiers dans la vue privilégiée. Les [règles API](https://developers.google.com/youtube/terms/developer-policies) imposent de préserver le contenu et d’apporter une valeur indépendante. Vérifier la différenciation du produit avant diffusion. Égaliseur et lecteur invisible exclus.

J1 utilise uniquement les outils Google manipulés par le testeur et une lecture publique séparée. Le choix du responsable pour J2 figure dans D14.

<a id="d14"></a>

## D14 · Autorisation OAuth accordée pour la lecture seule

> **Remplacée par [D25](#d25) (24 décembre 2026).** Texte conservé pour l’historique.

Le responsable autorise le jeton d’accès applicatif en mémoire uniquement. Cet accord lève le préalable documentaire de T06. Il ne vaut ni validation de J1 ni consentement Google des utilisateurs.

Après T05 favorable, [OAuth Desktop](https://developers.google.com/identity/protocols/oauth2/native-app) dans le navigateur système avec la seule portée `https://www.googleapis.com/auth/youtube.readonly`. Respecter [AGENTS.md](../AGENTS.md). Le client Rust limite les lectures aux trois méthodes de D13. Garder les données temporaires du flux en mémoire, ne jamais journaliser la réponse OAuth. Ne communiquer le jeton d’accès qu’à l’API officielle par en-tête HTTPS. Aucune transmission au lecteur ou à l’interface.

Écarter la reconnexion silencieuse par jeton de renouvellement et toute sauvegarde, même chiffrée. À la fin de la session, invalider aussi les requêtes en cours et ignorer leurs réponses tardives. Au redémarrage ou après expiration, proposer une nouvelle autorisation à l’initiative de l’utilisateur. Le navigateur système gère sa propre session indépendamment.

<a id="d15"></a>
## D15 · Identité Windows du banc de lecture hors Store

Pour J1, choisir un MSIX complet signé de test contenant l’exécutable Win32 et ses dépendances. Une installation associe le manifeste et le binaire testé. Réserver un nom stable au banc, compatible avec un nom d’hôte HTTPS, distinct du produit et de J0. La contrainte porte sur l’identité enregistrée. Le format MSIX complet est notre choix pour le banc. [Format du Referer exigé par YouTube](https://developers.google.com/youtube/terms/required-minimum-functionality#referer-format)

Le [paquet à emplacement externe](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps-overview) convient à un installateur existant mais ajoute la coordination du manifeste de l’exécutable et du paquet. Le [MSIX non signé](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package) contenant l’exécutable implique une installation pour tous les utilisateurs. Écarter ces deux variantes pour J1. Le raccourci, l’identifiant Tauri et le projet Cloud ne prouvent aucune identité du processus.

Construire avec MakeAppx et signer avec SignTool, éditeur du manifeste identique au sujet du certificat. T04a et T04 peuvent utiliser la session habituelle du poste Windows 11 Famille, sans VM. Isoler le banc par son identité MSIX, son exécutable distinct et un répertoire WebView2 dédié en mode InPrivate. Cette séparation protège les profils de J0 et du navigateur. Le programme Win32 déclaré `runFullTrust` dispose des droits de la session. Le lancer sans élévation. Garder clé, certificat et paquet hors Git.

Le testeur valide explicitement l’ajout temporaire de confiance et l’installation locale avant exécution. Le certificat public de signature dédié placé dans `LocalMachine/TrustedPeople` est reconnu à l’échelle du PC pour les paquets signés avec cette clé. Réserver l’élévation à la gestion de cette confiance. Exclure les racines de confiance, les modifications de stratégie et le mode développeur. La clé privée reste dans le magasin personnel du constructeur. Vérifier la signature et l’empreinte selon la [recette](tests/player.md), installer pour le seul utilisateur courant et retirer les ajouts de la séance même en cas d’échec. [Magasin requis par Microsoft](https://learn.microsoft.com/en-us/windows/msix/package/create-certificate-package-signing) [Signature MSIX](https://learn.microsoft.com/en-us/windows/msix/package/sign-msix-package-guide)

À chaque lancement, l’adaptateur Windows lit [GetCurrentPackageId](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getcurrentpackageid) et vérifie le nom et l’éditeur attendus. Toute absence, erreur ou divergence interdit la navigation du lecteur. Construire le Referer HTTPS avec le seul champ `PACKAGE_ID.name` comme hôte, sans version, architecture, éditeur, nom de famille de paquet ou AUMID. Le contrôle porte sur le processus qui héberge WebView2. Refaire la preuve avec le paquet de diffusion en T13. Réexaminer le format avant toute diffusion via le Store.

<a id="d16"></a>
## D16 · Redirections du lecteur Windows

Pour T04, conserver la navigation native directe et remplacer l’exigence de blocage avant émission de la première réponse D15 dans ESSAI.md. Comme en D10, WebView2 peut envoyer un GET pendant le traitement de l’annulation. Une destination peut donc connaître l’adresse réseau du poste et recevoir les en-têtes ordinaires du moteur. Ce risque résiduel est accepté pour le banc InPrivate limité à deux références publiques, sans connexion, OAuth ni IPC distant. Réexaminer cette limite en T05 avant toute généralisation. [Microsoft, Cancel](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2navigationstartingeventargs#get_cancel)

Installer les contrôles avant la navigation. Admettre une seule navigation principale vers l’URL exacte construite par Rust. Annuler toute redirection principale dans `NavigationStarting`, même vers le même hôte, sans ouverture externe. Invalider définitivement la tentative dès le refus, ignorer toute confirmation tardive et détruire la vue. Une réponse HTTP reçue pour la requête initiale, y compris un 3xx, ne suffit jamais à montrer le lecteur. Exiger aussi la réussite de la navigation courante et la source active exacte.

Limiter l’ajout du Referer D15 dans `WebResourceRequested` au premier document attendu. Comparer en mémoire l’en-tête effectif via `WebResourceResponseReceived`, qui observe la requête après envoi. Un contrôle serveur indépendant qualifie la portée de l’ajout sur le moteur testé. Écarter les en-têtes personnalisés de `NavigateWithWebResourceRequest`, que Microsoft décrit comme transmis aussi lors des redirections. Écarter un filtre global des documents qui affecterait les sous-trames. [Microsoft, observation et navigation avec en-têtes](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_2)

Appliquer la [recette T04](tests/player.md#redirection-t04) avant signature. Toute propagation de l’identité hors requête initiale, activation ou exécution de la cible, ou preuve incomplète bloque le MSIX. Consigner l’écart et revenir à Astra. Le test local ne garantit pas l’isolation réseau.

<a id="d17"></a>
## D17 · Dernier essai local de confinement du Referer

Le serveur témoin du même port a reçu le Referer complet sur le GET suivant un 302. Le résultat réseau pour l’autre port reste indéterminé. D16 reste le critère de réussite. D17 autorise un essai différent avant toute signature.

YouTube documente pour les applications de bureau un en-tête HTTP portant le nom de paquet Windows hors Store. Microsoft documente le retrait d’un en-tête dans WebResourceRequested lorsque la destination redirigée est indésirable. Ici toute seconde destination est indésirable, même sur la même origine. La documentation propose ce mécanisme sans garantir que le rappel précède chaque GET dans ce moteur. Le verdict appartient aux deux serveurs témoins. [Identification du lecteur YouTube](https://developers.google.com/youtube/terms/required-minimum-functionality#referer-format) · [Microsoft, traitement des en-têtes lors des redirections](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_2#navigatewithwebresourcerequest)

**Consigne pour Sol.** Sur la branche actuelle, réserver au plus une demi-journée au témoin local. Installer avant navigation un filtre de documents couvrant aussi les destinations inconnues. Garder l’ajout unique de D16 sur le premier document attendu. Dans les rappels suivants, retirer uniquement la valeur exacte ajoutée par le banc lorsqu’elle est héritée par une requête de document. Préserver les Referer ordinaires, le trafic des ressources, les en-têtes étrangers et tous les refus de navigation. Un filtre de documents peut aussi observer une iframe. Vérifier côté serveur que la sous-trame admise et ses ressources fonctionnent avec leurs en-têtes ordinaires. Aucun filtrage global du trafic, proxy, suivi manuel du 302 ou retransmission du HTML distant.

Exécuter séparément les scénarios admis, 302 même port, 302 autre port et réduction. Rapporter tous les verdicts indépendamment, y compris si un scénario échoue. Pour une cible, distinguer absence de GET après clôture du témoin, GET sans identité et GET avec identité. Les deux premiers résultats sont admissibles seulement si tous les contrôles D16 sur le document et son exécution passent. Une valeur contenant encore le nom de paquet hors requête initiale, un rappel trop tardif ou une preuve incomplète clôt cet essai. Dans ce cas suspendre la lecture intégrée et soumettre au responsable la lecture dans le navigateur système depuis les résultats et playlists RMusic. Seul son accord peut modifier le périmètre. Après réussite complète, reprendre la recette MSIX D15 et les deux écoutes. T05 reste obligatoire.

**Autres options vérifiées.** Les en-têtes de NavigateWithWebResourceRequest suivent explicitement les redirections, même entre origines. WebResourceResponseReceived permet une mesure après envoi. Un fichier HTML local sous hôte virtuel fournit une origine HTTPS à une iframe, mais Microsoft ne promet pas que son Referer naturel disparaîtra au premier 302. L’exemple YouTube avec baseURL concerne le mobile et son exception origin concerne SFSafariViewController. Aucune de ces options ne démontre à elle seule le confinement demandé sous Windows. [Contenu local WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/working-with-local-content#loading-local-content-by-using-virtual-host-name-mapping) · [Modes documentés par YouTube](https://developers.google.com/youtube/terms/required-minimum-functionality#set-the-referer)

<a id="d18"></a>
## D18 · Décision de faisabilité J1 (T05)

Bilan consolidé des bancs de J1 sur Windows 11 Famille build 26300 / WebView2 Evergreen 159.0.4402.78 :

- **T03 (catalogue et playlists)** : `search.list` 3/3, `playlists.list`/`playlistItems.list` 2/2 (dont une playlist privée), ordre et pagination confirmés, quota Google Cloud vérifié (`100` recherches/jour, `10 000` unités/jour). Les listes enregistrées appartenant à un tiers restent indéterminées et sont jugées facultatives par le testeur.
- **T04a (identité Windows)** : MSIX complet signé validé (`GetCurrentPackageId`), refus confirmé hors paquet et sur divergence nom/éditeur.
- **T04 (lecture Windows)** : le confinement par `WebResourceRequested` seul (D16/D17) échouait sur les redirections. L’interception WebView2 CDP `Fetch` limitée au document initial (`urlPattern` exact, `resourceType: "Document"`, stades `Request` et `Response`) résout les deux points :
  - stade `Request` : garantit le `Referer` exact `https://<PACKAGE_ID.name>/` avant émission via `Fetch.continueRequest` (contourne `referer-missing-by-engine` observé sur HTTPS réel dans `WebResourceResponseReceived`) ;
  - stade `Response` : continue les réponses admises via `Fetch.continueResponse` et avorte les statuts `301/302/303/307/308` via `Fetch.failRequest` (`Aborted`), avec `same target GET 0, other target GET 0` sur le témoin local.
  - Essai humain MSIX `0.1.5.0` : **2/2** sur deux références publiques issues de T03 (dont une de playlist), titre **RMusic T04 — Referer vérifié**, contrôles visibles sans erreur **153**, nettoyage confirmé par le testeur.

**Écarts et réserves pour J2–J4 :**
- Les listes enregistrées de tiers ne sont pas couvertes par `mine=true`.
- Sur le chemin nominal `Request`-stage, `register_verification` (`WebResourceResponseReceived`) est désormais court-circuité ; revérifier ce comportement à chaque montée de version majeure de WebView2 et en T13.
- Les connexions TCP anticipées (`TCP only 2` sur le témoin local) restent possibles avant fermeture de la vue ; aucun GET ni en-tête d’identité n’atteint toutefois les cibles.
- Refaire la preuve complète d’identité et de lecture sur le paquet de diffusion en **T13** (Windows) puis en **T15/T16** (macOS/Linux).
- Conformité D13/D14 maintenue : aucune clé partagée dans le binaire, portée `youtube.readonly` seule en mémoire Rust (sans stockage ni renouvellement), aucun cookie/jeton du site ou de la WebView, lecteur officiel visible intact.

**Décision proposée :** **J1 favorable — ouverture de J2 (T06/T07) autorisée sous réserve de confirmation finale du responsable.** L’accord OAuth pour T06 est déjà consigné en [D14](#d14).

## Transport HTTPS du Studio

`reqwest` est déjà présent via Tauri. Le transport des lectures D13 utilise son client bloquant avec Rustls sur un thread de travail. Il impose HTTPS sur l’hôte et les trois chemins de D13, désactive les redirections, les proxys automatiques et les relances, et borne les délais et la taille de réponse.

L’exception de licence dans `deny.toml` est limitée à la version verrouillée des données de certificats racines `webpki-root-certs`. Si ces données sont distribuées avec une version de RMusic, joindre le [texte CDLA-Permissive-2.0](https://cdla.dev/permissive-2-0/).

## Branchement OAuth Desktop du Studio

Sous Windows, le bouton de connexion lance le navigateur système depuis l’adaptateur natif. Le code à usage unique et le vérificateur PKCE servent uniquement au POST HTTPS vers le point d’échange fixe de Google. Le client réutilise la politique HTTPS sans redirection. Le JSON d’identifiants Desktop est lu depuis le profil Windows, hors dépôt. Le jeton d’accès reste en mémoire Rust et le réseau ne bloque ni l’interface ni la déconnexion. La génération de session est vérifiée avant et après toute lecture distante. La fermeture, l’annulation ou l’expiration invalident le résultat des opérations en cours. [Documentation OAuth Desktop](https://developers.google.com/identity/protocols/oauth2/native-app)

L’ouverture dans une WebView, un secret intégré au binaire et le renouvellement des jetons ont été écartés. Le parcours réel Google sera validé lors de la recette Windows du Studio.

<a id="d19"></a>
## D19 · Pont de session YouTube Music en coulisses *(suspendue par D20)*

> **Statut (0.1.9.0)** : développement **suspendu** par la décision [D20](#d20) (choix produit `1A`). La WebView masquée n’est pas retenue comme base de distribution publique tant que sa conformité aux règles des services API YouTube n’est pas établie. Le code reste temporairement dans le dépôt à titre de référence historique avant le basculement vers un lecteur officiel visible.

À la demande du responsable (utilisateur abonné YouTube Music Premium), RMusic a expérimenté le pilotage du client web officiel `music.youtube.com` chargé dans une WebView dédiée (`ytm-player`) et masquée après connexion :

- **Profil persistant isolé** (`ytm-session-webview` dans le dossier local applicatif). L’utilisateur s’authentifie directement sur la page officielle de Google. Fermer cette fenêtre la masque sans interrompre la session ni la lecture.
- **Aucune lecture de cookies, stockage ou jeton** : les scripts fixes de `src-tauri/src/ytm.rs` ne lisent que `#movie_player`, `navigator.mediaSession` et le booléen `ytcfg.get('LOGGED_IN')`. Aucune chaîne issue de l’interface ou de la page n’est injectée dans un script.
- **Navigation fermée et aucune capability IPC** : `ytm-player` n’accepte qu’une liste blanche explicite d’hôtes officiels (`music.youtube.com`, `www.youtube.com`, `m.youtube.com`, `accounts.youtube.com`, `consent.youtube.com`, `accounts.google.com`, `consent.google.com`, `gds.google.com`, `www.google.com`, `accounts.google.<tld>`), refuse les nouvelles fenêtres et téléchargements, et n’a accès à aucune commande Tauri.
- **Échange de données validé côté Rust** : les instantanés retournés par la page sont bornés (32 Kio), typés, tronqués et leurs pochettes sont téléchargées par `ThumbnailFetcher` en `data:` URI validées par octets magiques pour préserver la CSP stricte.
- **Risque identifié** : le pilotage d’une session web en arrière-plan est contraire à la restriction de lecture hors écran des règles YouTube API et peut casser si la structure de `music.youtube.com` évolue.

<a id="d20"></a>
## D20 · Orientation produit 0.1.9.0 (1A, 2A, 3B)

À la suite de l’audit complet de `0.1.8.1` (`d605a7f`), le responsable fixe trois décisions directrices consignées dans [ROADMAP.md](ROADMAP.md) :

1. **1A — Lecture YouTube officielle visible** : la distribution publique repose sur un lecteur officiel visible et conforme. Le développement de la WebView YouTube Music masquée ([D19](#d19)) est suspendu.

<a id="d21"></a>
## D21 · Portée optionnelle `youtube.force-ssl` pour les likes (`videos.rate`)

> **Remplacée par [D25](#d25) (24 décembre 2026).** Texte conservé pour l’historique.

> **Mise à jour (24 décembre 2026 — accord explicite du responsable)** : le responsable autorise l’activation du profil `OptInLikesWrite` (`youtube.force-ssl`) pour permettre l’écriture des likes YouTube (`videos.rate`), **strictement limitée à `like` et `none`** (jamais `dislike` ni aucune autre écriture). La portée par défaut reste `youtube.readonly` tant qu’une nouvelle autorisation explicite n’est pas accordée.

- **Profil optionnel isolé** : `src-tauri/src/auth.rs` définit `AuthScopeProfile::OptInLikesWrite` (`youtube.force-ssl`) et `AccessToken::can_write_ratings()`.
- **Usage strictement borné** : `src-tauri/src/https.rs` (`validate_rate_destination`) et `src-tauri/src/youtube_ratings.rs` n’exposent que `POST /youtube/v3/videos/rate` limité à `like` ou `none` (jamais `dislike`). Aucune méthode d’écriture générique n’est exposée au JS.
- **Refus et retour arrière** : un refus ou une annulation conserve l’accès en lecture seule (`youtube.readonly`, `set_track_rating` retourne `scope_required`). Un like YouTube n’est jamais remplacé silencieusement par un favori local RMusic.
- **Jetons** : exclusivement en mémoire Rust (et jeton de renouvellement chiffré nativement par Windows Credential Manager selon [D23](#d23)), détruits à la déconnexion explicite ou révocation.

<a id="d23"></a>
## D23 · Session OAuth persistante via le coffre natif OS *(amende D14)*

> **Remplacée par [D25](#d25) (24 décembre 2026).** Texte conservé pour l’historique.

> **Décision explicite du responsable (24 décembre 2026)** : l’utilisateur reste connecté entre deux ouvertures/fermetures de RMusic tant qu’il ne clique pas explicitement sur **Se déconnecter** (ou que Google ne révoque pas l’autorisation).

- **Stockage OS uniquement** : sous Windows, seul le `refresh_token` opaque est enregistré dans **Windows Credential Manager** (`src-tauri/src/platform/windows/cred_store.rs`, cible `RMusic/google_oauth_refresh_v1`), chiffré par l’OS. Aucun fichier texte/JSON sur disque, aucun `localStorage`, aucun journal, aucune exposition IPC ni WebView.
- **Reprise silencieuse** : au démarrage, `commands::restore_session` recharge le jeton de renouvellement côté Rust et obtient un nouveau jeton d’accès en mémoire via `oauth::refresh`.
- **Déconnexion explicite et révocation** : `commands::disconnect()` supprime immédiatement l’entrée Windows Credential Manager et purge l’état mémoire. En cas d’erreur `InvalidScope` / `InvalidResponse` / `AccessDenied` au renouvellement, l’entrée est également supprimée.
- **Fermeture normale de la fenêtre** : `shutdown()` purge la mémoire du processus mais conserve le jeton de renouvellement OS pour la prochaine ouverture.

<a id="d22"></a>
## D22 · Sortie de la WebView `ytm_session` masquée avant diffusion publique

Conformément à [D20](#d20) et au cahier des charges (`02-GOOGLE.md`, `R41`), le chemin `commands::select` → `ytm_session::YtmSession::open_track` (WebView `ytm-player` masquée héritée de [D19](#d19)) est **strictement interdit pour toute diffusion publique**.

- **Architecture cible pour la bêta publique** : réactiver la surface officielle visible (`player::open_studio_player`, dimensions minimales 200 × 200 px, cible 480 × 270 px 16:9, sans masquage ni recouvrement, Referer Windows `https://<PACKAGE_ID.name>/` validé en T04/D18).
- **Repli explicite** : lorsqu’une vidéo refuse l’intégration (`embeddable = false` ou erreur lecteur officiel), afficher une carte honnête proposant l’ouverture sur le site officiel dans le navigateur système.
- **Audio seul** : jamais simulé ni proposé pour YouTube tant qu’un fournisseur compatible `audioOnly` n’est pas autorisé.
- **Contrôle de build** : aucune version de diffusion publique (`1.0.0`) ne peut être publiée tant que `R41` reste bloqué sur `D19`.
2. **2A — Recentrage hors audio local** : la page Musique locale et les imports de fichiers/dossiers sont retirés de l’expérience principale (Jalon 2). Le moteur audio local reste temporairement gelé dans Git.
3. **3B — Règle OAuth [D14](#d14) différée** : le jeton `youtube.readonly` reste strictement en mémoire Rust pour l’instant. La distinction UX entre autorisation API et session du site sera clarifiée au Jalon 3, et toute évolution de la persistance OAuth fera l’objet d’une décision explicite ultérieure.

<a id="d24"></a>
## D24 · Lecture directe des flux publics dans le moteur Rust *(remplace D19, D20 point 1 et D22 pour la lecture)*

> **Décision explicite du responsable (24 décembre 2026)** : RMusic se rapproche de projets libres non affiliés à Google comme Sonara-Music. L’interdiction d’extraire les flux YouTube est levée pour la **lecture seulement**.

- **Fonctionnement** : `src-tauri/src/innertube.rs` demande anonymement les flux audio d’un titre à `www.youtube.com`, puis `src-tauri/src/stream_source.rs` les lit par blocs depuis `*.googlevideo.com` et `src-tauri/src/audio_engine.rs` les décode. Le même moteur sert l’audio local et YouTube.
- **Limites conservées** : aucun téléchargement ni cache disque, aucun contournement de DRM, de Premium, d’âge ou de contrôle anti-robot, aucun cookie ni jeton Google utilisé pour la lecture. Seul l’identifiant de visite anonyme remis par YouTube est gardé en mémoire. L’adresse du flux ne passe ni par l’IPC ni par les journaux.
- **Risque accepté** : cet usage n’est pas officiel et contrevient aux conditions d’utilisation de YouTube. Il peut cesser de fonctionner sans préavis, entraîner un blocage temporaire de l’adresse IP ou une demande de retrait du dépôt.
- **Licence** : Sonara-Music est sous GPL-3.0 et RMusic sous MIT. On s’en inspire sans copier son code.
- **Transition** : le catalogue est couvert par [D25](#d25). L’ancien lecteur officiel et la WebView `ytm-player` ne sont plus utilisés pour lire un titre et seront retirés une fois ce parcours validé.

<a id="d25"></a>
## D25 · Catalogue public sans compte, fin de l’API Google *(remplace D14, D21 et D23)*

> **Décision explicite du responsable (24 décembre 2026)** : le projet Google Cloud est supprimé. RMusic n’utilise plus YouTube Data API, OAuth ni aucun compte Google.

- **Fonctionnement** : `src-tauri/src/catalog.rs` interroge anonymement `music.youtube.com` pour la recherche et les tendances. Aucun compte, clé personnelle, cookie ni jeton.
- **Retiré** : connexion Google, playlists, abonnements et likes YouTube. Les favoris, playlists et l’historique propres à RMusic restent locaux.
- **Nettoyage** : au démarrage, RMusic efface l’autorisation que ses anciennes versions avaient placée dans le Gestionnaire d’identifiants Windows (`RMusic/google_oauth_refresh_v1`).
- **Références** : `trackRef` est une empreinte stable de l’identifiant du titre. La correspondance n’est gardée qu’en mémoire : après un redémarrage, un favori doit réapparaître dans une recherche ou les tendances avant d’être lisible. Une bibliothèque durable lèvera cette limite.
- **Risque accepté** : le même que [D24](#d24). L’absence de compte évite une sanction sur un compte Google relié à l’application, pas le caractère non officiel de l’usage.
