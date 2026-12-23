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
| Amorçage unique et refus du retour à la page vide | Non testé |
| Redirection autorisée et titre neutre en transit | Non testé |
| Redirection interdite et annulation | Non testé |
| Navigations superposées et fin obsolète | Non testé |
| Échec réseau et maintien du titre neutre | Non testé |
| Succès courant et hôte confirmé | Non testé |

Consigner le commit, les versions et les écarts sans URL ni données de session. En cas de doute sur le titre, arrêter avant la saisie.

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
