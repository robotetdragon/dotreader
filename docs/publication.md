---
title: Publication
date: 2026-12-20
tags: [dotreader, publication, github]
icon: LiRocket
sources: [.github/workflows/fabrique.yml, packaging/build-msi.ps1, packaging/dotreader.wxs, build.rs, Cargo.toml]
---

# Publication

GitHub fabrique DotReader pour Windows à chaque envoi sur `main`, et publie une version quand on envoie une étiquette comme `v0.1.0`.

| Fichier publié | Contenu |
|---|---|
| `dotreader-windows.msi` | L'installateur : programme dans `C:\Program Files\DotReader`, raccourci dans le menu Démarrer |
| `dotreader-windows.zip` | `DotReader.exe` et les licences |
| `….minisig` | La signature de chaque fichier |

Linux est mis de côté pour l'instant.

Rien n'est publié si un essai échoue, si l'étiquette et `Cargo.toml` ne donnent pas la même version, ou si la signature manque.

## À faire une seule fois

### 1. Créer la clé de signature

Elle prouve qu'un fichier vient bien de toi. Garde une copie de `dotreader.key` en lieu sûr, hors de Nextcloud : sans elle, les versions déjà installées refuseront les suivantes.

```powershell
cargo install rsign2 --locked
```

```powershell
rsign generate -E --unencrypted -p D:\Nextcloud\play\dotreader\dotreader.pub -s $HOME\dotreader.key
```

`dotreader.pub` est publique et va dans le dépôt. `dotreader.key` est secrète : elle n'a pas de mot de passe, ne la partage avec personne.

> [!WARNING]
> Garde `-E` et `--unencrypted`. Sans `-E`, la clé est d'un type trop récent pour le `minisign` d'Ubuntu 24.04, utilisé par GitHub. Avec `-W`, il attend un mot de passe et la publication échoue.

### 2. Confier la clé secrète à GitHub

Une fois le dépôt créé :

```powershell
Get-Content -Raw $HOME\dotreader.key | gh secret set MINISIGN_CLE --repo robotetdragon/dotreader
```

### 3. Facultatif : la clé Google

Pour que personne n'ait à créer la sienne, ajoute les secrets `DOTREADER_GOOGLE_ID` et `DOTREADER_GOOGLE_SECRET`. Voir [Clé Google Drive](google-drive.md).

## À chaque version

1. Change `version` dans `Cargo.toml`, puis lance `cargo build` pour mettre `Cargo.lock` à jour.
2. Enregistre et envoie sur `main`. Attends que la fabrication soit verte.
3. Pose l'étiquette et envoie-la : `git tag v0.1.0`, puis `git push origin v0.1.0`.

Sans certificat payant, Windows SmartScreen peut avertir au premier lancement.

## L'installateur

Windows demande une autorisation administrateur, car le programme va dans Program Files. Installer une version plus récente remplace l'ancienne.

Les réglages, les flux et les articles restent dans `%APPDATA%\DotReader`, propres à chaque utilisateur. L'installateur n'y touche pas, même à la désinstallation.

Pour le construire ici, après `cargo build --release` :

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build-msi.ps1
```

Le résultat est `dist/dotreader-windows.msi`.

## Vérifier un fichier à la main

```powershell
rsign verify dotreader-windows.zip -p dotreader.pub
```

Related: [Compilation et essais](compilation.md), [Décisions](decisions.md), [Avancement](avancement.md)
