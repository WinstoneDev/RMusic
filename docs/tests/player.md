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
