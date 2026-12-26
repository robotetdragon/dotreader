---
title: Compilation et essais
date: 2026-12-20
tags: [oto-reader, compilation, tests]
icon: LiHammer
sources: [Cargo.toml, src/essai.rs]
---

# Compilation et essais

Même outillage qu'Oto Player : Rust `stable-x86_64-pc-windows-gnu` et MinGW-w64 dans le PATH.

```powershell
cargo test
cargo build --release
```

Le dossier `target` est gardé hors de Nextcloud par un réglage propre à chaque machine, `.cargo/config.toml`. L'exécutable est copié dans `dist/DotReader.exe`.

Pour Linux, il faut aussi `nasm`. L'[archive et le script d'installation](publication.md#linux) sont dans `packaging/`.

## Essais dans la vraie fenêtre

Les versions de développement rejouent des gestes et prennent des captures :

| Variable | Rôle |
|---|---|
| `DOTREADER_DONNEES` | Dossier de données séparé, pour ne pas toucher aux vraies |
| `DOTREADER_ESSAI` | Gestes séparés par `;`, par exemple `attend:4000;touche:J;photo:a.rgba;fin` |
| `DOTREADER_VERSIONS` | Adresse d'un faux serveur de versions, pour essayer la [mise à jour](mise-a-jour.md) |
| `DOTREADER_CLE` | Clé publique jetable qui va avec |

Gestes : `attend`, `souris`, `clic`, `presse`, `lache`, `molette`, `touche`, `texte`, `taille`, `photo`, `fin`. Une photo est un fichier brut : largeur et hauteur sur 4 octets, puis les pixels RGBA.

## Vérifier l'extraction d'une page

Montre ce que l'appli tire d'une vraie page :

```powershell
$env:DOTREADER_PAGE="https://adresse-de-l-article"; cargo test sonde -- --ignored --nocapture
```

## Pas encore vérifié

Linux sur une vraie machine. L'appli a tourné dans WSL (Ubuntu 24.04), et GitHub vérifie à chaque fabrication qu'elle s'ouvre dans un Fedora vide.

Related: [Architecture](architecture.md), [Avancement](avancement.md)
