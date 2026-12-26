---
title: Publication
date: 2026-12-20
tags: [oto-reader, publication, github]
icon: LiRocket
sources: [.github/workflows/fabrique.yml, packaging/archive-linux.sh, packaging/installe.sh, packaging/build-msi.ps1, packaging/dotreader.wxs, build.rs, Cargo.toml]
---

# Publication

GitHub fabrique Oto Reader pour Windows et Linux à chaque envoi sur `main`, et publie une version quand on envoie une étiquette comme `v0.2.0`.

| Fichier publié | Contenu |
|---|---|
| `dotreader-windows.msi` | L'installateur : programme dans `C:\Program Files\DotReader`, raccourci dans le menu Démarrer |
| `dotreader-windows.zip` | `DotReader.exe` et les licences |
| `dotreader-linux.tar.gz` | Le programme, l'icône, les licences et `installe.sh` |
| `….minisig` | La signature de chaque fichier |

Rien n'est publié si un essai échoue, si l'étiquette et `Cargo.toml` ne donnent pas la même version, ou si la moitié de la clé de signature manque. Tant qu'aucune clé n'existe, la version est publiée sans signature, et sa page le dit.

## À faire une seule fois

Fait le 20 décembre 2026 pour la clé de signature. À refaire seulement si la clé est perdue ; il faudrait alors réinstaller Oto Reader à la main sur chaque machine.

### 1. Créer la clé de signature

Elle prouve qu'un fichier vient bien de toi. Garde une copie de `dotreader.key` en lieu sûr, hors de Nextcloud : sans elle, les versions déjà installées refuseront les suivantes.

```powershell
cargo install rsign2 --locked
```

```powershell
rsign generate -E --unencrypted -p D:\Nextcloud\Dot\dotreader\dotreader.pub -s $HOME\dotreader.key
```

`dotreader.pub` est publique et va dans le dépôt. `dotreader.key` est secrète : elle n'a pas de mot de passe, ne la partage avec personne.

> [!WARNING]
> Garde `-E` et `--unencrypted`. Sans `-E`, la clé est d'un type trop récent pour le `minisign` d'Ubuntu 24.04, utilisé par GitHub. Avec `-W`, il attend un mot de passe et la publication échoue.

### 2. Confier la clé secrète à GitHub

```powershell
Get-Content -Raw $HOME\dotreader.key | gh secret set MINISIGN_CLE --repo robotetdragon/dotreader
```

### 3. Facultatif : la clé Google

Pour que personne n'ait à créer la sienne, ajoute les secrets `DOTREADER_GOOGLE_ID` et `DOTREADER_GOOGLE_SECRET`. Voir [Clé Google Drive](google-drive.md).

## À chaque version

1. Change `version` dans `Cargo.toml`, puis lance `cargo build` pour mettre `Cargo.lock` à jour.
2. Enregistre et envoie sur `main`. Attends que la fabrication soit verte.
3. Pose l'étiquette et envoie-la : `git tag v0.2.0`, puis `git push origin v0.2.0`. La publication prend environ 20 minutes.

Sans certificat payant, Windows SmartScreen peut avertir au premier lancement.

## L'installateur

Windows demande une autorisation administrateur, car le programme va dans Program Files. Installer une version plus récente remplace l'ancienne. Le numéro de `Cargo.toml` doit donc changer à chaque nouvel installateur, même pour un essai : Windows ne remplace pas un programme par le même numéro.

Les réglages, les flux et les articles restent dans `%APPDATA%\DotReader`, propres à chaque utilisateur. L'installateur n'y touche pas, même à la désinstallation.

Pour le construire ici, après `cargo build --release` :

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build-msi.ps1
```

Le résultat est `dist/dotreader-windows.msi`.

## Linux

`installe.sh` copie le programme dans `~/.local/bin` et l'ajoute au menu, sans droits administrateur. `sh installe.sh --retire` le désinstalle. Les flux et réglages, dans `~/.local/share/DotReader`, ne sont jamais touchés.

`packaging/archive-linux.sh` prépare l'archive. La fabrication ouvre ensuite Oto Reader dans un Fedora vide pour vérifier qu'il démarre. Il faut un Linux avec glibc 2.39 ou plus : Fedora 40, Ubuntu 24.04.

## Vérifier un fichier à la main

```powershell
rsign verify dotreader-windows.zip -p dotreader.pub
```

Related: [Mise à jour en un clic](mise-a-jour.md), [Compilation et essais](compilation.md), [Décisions](decisions.md), [Avancement](avancement.md)
