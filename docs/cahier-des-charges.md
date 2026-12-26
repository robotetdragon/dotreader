---
title: Cahier des charges
date: 2026-12-20
tags: [oto-reader, specification]
icon: LiClipboardList
---

# Cahier des charges

> [!NOTE]
> Copie du document de départ ([l’original](archives/lecteur-rss-cahier-des-charges.md)). Les choix faits depuis sont dans les [décisions](decisions.md).

Petit lecteur RSS de bureau, en Rust, utilisé au quotidien sur plusieurs machines et publié sur GitHub.

## Principes

- Seulement les fonctions utiles, rien de plus.
- Même style graphique que le lecteur audio : thème sombre, accent corail.
- Aucun serveur à installer : la synchro passe par un simple fichier sur Nextcloud.

## Machines cibles

- PC Windows (RTX 3070)
- ThinkPad X1 Extreme Gen 3 (Fedora Linux)
- Dell Inspiron 16 Plus

## Stack technique

| Rôle | Crate |
|---|---|
| Interface | `eframe` / `egui` |
| Requêtes HTTP | `reqwest` |
| Lecture des flux RSS / Atom | `feed-rs` |
| Extraction du texte propre | `readability` (ou équivalent) |
| Synchro WebDAV | requêtes HTTP `GET` / `PUT` via `reqwest` |
| OPML | `roxmltree` (voir [Décisions](decisions.md)) |
| HTML vers Markdown | écrit dans l'appli (voir [Décisions](decisions.md)) |
| Mise à jour automatique | `self_update` (avec signature) |
| Stockage local | `serde` + JSON (ou SQLite si besoin) |

## Fonctionnalités

### 1. Interface

- Trois colonnes : flux à gauche, liste des articles au centre, lecture à droite.
- Compteur d'articles non lus par flux.
- Navigation au clavier : `J` / `K` pour article suivant / précédent, `Entrée` pour ouvrir dans le navigateur, `S` pour sauvegarder.
- Ajout d'un flux en collant l'adresse d'un site : détection automatique du flux.

### 2. Lecture intégrée

- Affichage de l'article en texte propre, sans pubs ni menus.
- Images de l'article affichées si possible.
- Bouton pour ouvrir l'original dans le navigateur.

### 3. Synchronisation via WebDAV (Nextcloud)

- Un fichier `lecteur-rss.json` dans un dossier Nextcloud.
- Contenu du fichier : la liste des flux, les identifiants des articles lus, les articles sauvegardés.
- Les articles eux-mêmes ne sont pas synchronisés : chaque machine les télécharge depuis les sites.
- Règle de fusion, jamais d'écrasement :
  - un article lu sur une machine est lu partout ;
  - un flux ajouté sur une machine apparaît partout ;
  - une suppression de flux est horodatée pour l'emporter sur un ancien ajout.
- Synchro au démarrage, à la fermeture et toutes les X minutes.
- Connexion en HTTPS avec un mot de passe d'application Nextcloud (pas le mot de passe principal).
- Fonctionne aussi hors de chez soi.
- Ajout du 20 décembre 2026 : FTP et Google Drive aussi. Voir [Synchronisation](synchronisation.md).

### 4. Import / export OPML

- Import d'abonnements depuis n'importe quel autre lecteur RSS.
- Export de tous les abonnements en `.opml`.

### 5. Sauvegarde d'articles et export Markdown

- Bouton pour sauvegarder un article.
- Export en fichier `.md` avec :
  - titre ;
  - source et lien d'origine ;
  - date ;
  - texte propre.
- Prêt à déposer dans le coffre Obsidian.

### 6. Mise à jour en un clic

- Au démarrage, vérification de la dernière Release sur GitHub (une seule requête, sans compte).
- Si une nouvelle version existe : bandeau discret « Version X disponible » avec un bouton **Mettre à jour**.
- Au clic : téléchargement du bon fichier pour la machine, remplacement de l'exécutable, redémarrage.
- Fichiers de Release signés : l'appli refuse un fichier dont la signature ne correspond pas.
- Option dans les réglages pour désactiver la vérification.
- Pas de mise à jour silencieuse.

### 7. Publication GitHub

- GitHub Action déclenchée à chaque Release (`v1.2.0`, etc.).
- Compilation automatique pour Windows et Linux.
- Noms de fichiers fixes :
  - `lecteur-rss-windows.zip`
  - `lecteur-rss-linux.tar.gz`
- Signature des fichiers dans l'Action.
- Note : sans certificat payant, Windows SmartScreen peut avertir au premier lancement.

## À fournir le jour du démarrage

- 3 ou 4 sites à suivre en premier, pour les tests et les captures d'écran.
- L'adresse du Nextcloud et le dossier où ranger le fichier de synchro.
- Le nom définitif de l'appli et du dépôt GitHub.

## Ordre de développement proposé

1. Interface et lecture des flux en local.
2. Lecture intégrée.
3. Import / export OPML.
4. Sauvegarde et export Markdown.
5. Synchro WebDAV.
6. GitHub Action et Releases.
7. Mise à jour en un clic.

Related: [Décisions](decisions.md), [Avancement](avancement.md)
