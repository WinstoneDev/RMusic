# T04a · Banc d’identité Windows

Le banc ouvre une fenêtre WebView2 locale vide. Le titre natif indique le résultat du contrôle de l’identité du processus. Le banc de lecture T04 dépend de cette vérification. [D15](../DECISIONS.md#d15)

## Construire et signer sur le poste de développement

Lancer PowerShell depuis la racine du dépôt avec Rust `x86_64-pc-windows-msvc` comme hôte. Adapter le chemin du SDK à la version x64 installée. Les fichiers générés sont placés sous `src-tauri/target/`, ignoré par Git. Utiliser un répertoire neuf par version du banc.

```powershell
$sdk = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64'
cargo build --manifest-path src-tauri/Cargo.toml --locked --features identity-bench --bin rmusic-identity --target-dir src-tauri/target/t04a
if ($LASTEXITCODE -ne 0) { throw 'Échec de compilation' }
$output = (New-Item -ItemType Directory -Path src-tauri/target/t04a/msix).FullName
$stage = (New-Item -ItemType Directory -Path (Join-Path $output stage)).FullName
Copy-Item -LiteralPath 'packaging/windows/test/AppxManifest.xml' -Destination $stage
Copy-Item -LiteralPath 'packaging/windows/test/Assets' -Destination $stage -Recurse
Copy-Item -LiteralPath 'src-tauri/target/t04a/debug/rmusic-identity.exe' -Destination $stage
$package = Join-Path $output 'rmusic-identity.msix'
& (Join-Path $sdk 'MakeAppx.exe') pack /d $stage /p $package
if ($LASTEXITCODE -ne 0) { throw 'Échec MakeAppx' }

$certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=RMusic Identity Bench' -CertStoreLocation 'Cert:\CurrentUser\My' -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddDays(30)
& (Join-Path $sdk 'SignTool.exe') sign /fd SHA256 /sha1 $certificate.Thumbprint $package
if ($LASTEXITCODE -ne 0) { throw 'Échec SignTool' }
Export-Certificate -Cert $certificate -FilePath (Join-Path $output 'rmusic-identity.cer')
$certificate.Thumbprint
```

Conserver localement l’empreinte relevée à la signature. Réutiliser le certificat de signature pour T04 avec le même éditeur et une version de paquet supérieure. [Signature de test Microsoft](https://learn.microsoft.com/en-us/windows/msix/package/create-certificate-package-signing)

## Vérifier sur le PC du testeur

Pour reprendre T04a, utiliser les fichiers existants de `src-tauri/target/t04a/msix/`. Refaire la construction uniquement si les sources ont changé ou si la signature doit être renouvelée. Le profil du banc doit être distinct de J0, avec un répertoire WebView2 dédié et le mode InPrivate actif.

1. Relever build Windows et version WebView2. Sur le poste de construction, lancer directement `src-tauri/target/t04a/debug/rmusic-identity.exe`. Attendre le titre **RMusic T04a — Identité refusée**, puis fermer la fenêtre.
2. Depuis le dossier du MSIX, comparer les empreintes du fichier public, du signataire du paquet et du certificat personnel dédié relevé à la signature. Vérifier la période de validité et le sujet `CN=RMusic Identity Bench`. Relever la présence initiale du certificat dans **Personnes de confiance** et du paquet dans la session. En cas de divergence, suspendre. Si le paquet est déjà présent, suspendre l’installation pour préserver l’état initial. Une version différente pourrait être remplacée et un numéro de version identique ne garantit pas que le binaire installé est celui du banc.
3. Expliquer au testeur la portée machine de la confiance et obtenir son accord pour l’ajout temporaire et l’installation. Dans PowerShell administrateur, importer uniquement le fichier public vérifié si la confiance est absente. Laisser le testeur valider l’invite Windows. Revenir dans PowerShell ordinaire, dans le même dossier. Avant l’installation, vérifier avec SignTool en mode `verify /pa` que la signature du MSIX est valide et que le signataire correspond toujours au certificat attendu. Si le contrôle échoue, passer au nettoyage.

   Utiliser le magasin `Cert:\LocalMachine\TrustedPeople` pour le certificat public. Installer le paquet vérifié avec `Add-AppxPackage` dans la session ordinaire du testeur.

4. Lancer **RMusic T04a** depuis le menu Démarrer. Attendre **RMusic T04a — Identité conforme**. Vérifier la fermeture. Le test Rust de comparaison couvre les deux divergences simulées. Reporter les catégories observées dans `docs/ESSAI.md`.
5. À la fin de chaque séance, y compris après un échec, fermer le banc. Si le paquet a été ajouté pendant cette séance, vérifier son nom, son éditeur et sa version puis désinstaller cette instance de la session courante. Dans le gestionnaire de certificats de l’ordinateur local, retirer uniquement la confiance ajoutée à l’étape 3, par empreinte. Vérifier le retour à l’état initial du paquet et de la confiance. Signaler immédiatement tout retrait incomplet. Pour une séance T04 ultérieure, reprendre les contrôles avec le nouveau MSIX. Retirer le certificat de signature dédié du magasin personnel du poste de construction après T04 ou en cas d’abandon.

## T04 · Banc de lecture Windows

<a id="redirection-t04"></a>
### Témoin local obligatoire avant signature

Reprendre par [D17](../DECISIONS.md#d17) et relever chaque scénario indépendamment. Appliquer [D16](../DECISIONS.md#d16) avec les gestionnaires du banc réel et deux ports de boucle locale réservés au test. Reprendre les observateurs du [banc T01](../PLAN.md#refus-t01). Ne conserver que des compteurs et verdicts en mémoire.

1. Sur une navigation réussie, vérifier côté serveur le Referer D15 exact sur le document initial. Charger une sous-trame et une image, confirmer leur réception sans cette identité. Vérifier la confirmation native puis la destruction à la réduction indépendamment du scénario de refus.
2. Servir une cible HTML 200 sans cache dont le script local appelle un chemin témoin. Vérifier d’abord que ce signal fonctionne sur une navigation admise, avec un compteur séparé. Aucun script injecté dans le lecteur.
3. Dans des vues neuves, faire répondre le document initial par un 302 vers un autre chemin du même port puis, dans un essai distinct, vers le second port. Vérifier l’en-tête initial. Distinguer connexion seule, requête vers la cible et trafic annexe. Examiner tous les Referer reçus, sans journal brut. Toute présence de l’hôte du paquet ailleurs que sur la requête initiale échoue. Un GET sans cette identité est admissible. Attendre la fin des lectures avant de conclure, classer toute lecture ambiguë indéterminée.
4. Suivre la navigation principale par identifiant depuis le départ. Exiger le refus natif de la redirection, aucune source active interdite même transitoire, aucun démarrage de contenu de la cible, aucun signal du script, aucune confirmation ou ouverture externe et la destruction de la vue. Observer jusqu’à la fermeture effective. Si la fermeture empêche de vérifier l’annulation, différer la destruction dans le seul témoin jusqu’à la fin annulée du même identifiant. Toute preuve manquante suspend T04.

Depuis la racine du dépôt, exécuter le témoin graphique dans la session Windows du testeur.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --locked --features player-bench --bin rmusic-player --no-run
cargo test --manifest-path src-tauri/Cargo.toml --locked --features player-bench --lib player_network_and_minimize -- --ignored
```

Construire `rmusic-player` avec `cargo build --manifest-path src-tauri/Cargo.toml --locked --features player-bench --bin rmusic-player --target-dir src-tauri/target/t04`. Reprendre la recette MakeAppx du T04a avec un nouveau dossier `src-tauri/target/t04/msix`. Copier `packaging/windows/test/AppxManifest.player.xml` dans le dossier de préparation sous le nom `AppxManifest.xml`, puis les mêmes images et `src-tauri/target/t04/debug/rmusic-player.exe`. Le MSIX de lecture est en version `0.1.1.0`. Garder le nom et l’éditeur du premier banc. Faire signer le paquet par le certificat de test T04a encore valide. Réutiliser son fichier public après vérification de l’empreinte.

1. Vérifier le titre **RMusic T04 — Identité refusée** au lancement direct de l’exécutable exact du paquet. Fermer cette fenêtre.
2. Appliquer les vérifications, l’accord du testeur et l’installation de la recette T04a au nouveau MSIX. Ouvrir **RMusic T04** depuis Démarrer. Attendre **RMusic T04 — Identité conforme** et le formulaire local.
3. Prendre deux vidéos publiques déjà retrouvées en T03, dont une qui figure dans une playlist. Dans la réponse de recherche, repérer `id.videoId`. Dans le banc, saisir cet identifiant seul puis cliquer sur **Ouvrir le lecteur**. Fermer la fenêtre du lecteur avant toute nouvelle sélection. Attendre **RMusic T04 — Referer vérifié** dans la fenêtre du lecteur. En cas d’échec, consigner le titre natif ou le code du lecteur 101, 150 ou 153 s’il est affiché.
4. Pour chaque titre, démarrer à la main, écouter 60 secondes et essayer pause et reprise. Vérifier que les contrôles et les liens offerts par YouTube fonctionnent et que les contrôles restent visibles à la taille minimale. Pour un lien « Regarder sur YouTube », vérifier la destination dans le navigateur système, puis fermer l’onglet du test avant de vérifier l’arrêt du son.
5. Après la première lecture, réduire la fenêtre de la vidéo en plein morceau. Vérifier qu’elle disparaît et que le son s’arrête. Après la seconde lecture, fermer la fenêtre de la vidéo en plein morceau et vérifier à nouveau l’arrêt du son. Fermer ensuite le formulaire. Reporter les seuls nombres et catégories de résultat dans ESSAI.md.
6. Vérifier le retrait du paquet de cette séance et de la confiance temporaire selon la recette T04a. Après la dernière séance T04, retirer le certificat de signature dédié du magasin personnel.
