---
title: Architecture
date: 2026-12-20
tags: [oto-reader, architecture]
icon: LiNetwork
sources: [src/main.rs, src/complet.rs, src/images.rs, src/formats.rs, src/suivi.rs, src/note.rs, src/opml.rs, src/app.rs, src/modele.rs, src/reseau.rs, src/recherche.rs, src/fusion.rs, src/synchro.rs, src/app/liaison.rs, src/app/trouves.rs, src/texte.rs, src/css.rs, src/lecture.rs, src/dessin.rs, src/theme.rs, src/systeme.rs, src/icone.rs, src/essai.rs, build.rs]
---

# Architecture

Un seul exécutable en Rust, avec egui/eframe 0.29 comme Oto Player.

| Module | Rôle |
|---|---|
| `src/main.rs` | Création de la fenêtre sans bordure |
| `src/app.rs` | État de l'appli, clavier, barre de titre, colonnes, réglages, ajout d'un flux |
| `src/app/liaison.rs` | Synchro côté fenêtre : moments, résultat, connexion |
| `src/app/trouves.rs` | Choix parmi les flux trouvés sur un site |
| `src/modele.rs` | Abonnements, articles, réglages, fusion et fichiers JSON |
| `src/complet.rs` | Texte complet tiré de la page ([Lecture intégrée](lecture-integree.md)) |
| `src/images.rs` | Téléchargement et cache des images et vignettes |
| `src/note.rs` | [Export en Markdown](export-markdown.md) |
| `src/opml.rs` | Import et export de la liste des flux |
| `src/formats.rs` | Décodage : formats courants, AVIF, SVG, animations |
| `src/suivi.rs` | Santé des flux ([Gestion des flux](gestion-des-flux.md)) |
| `src/copies.rs` | [Copies de sécurité](copies-de-securite.md) |
| `src/reseau.rs` | Téléchargement, lecture RSS / Atom, encodages |
| `src/recherche.rs` | Recherche des flux d'un site ([Gestion des flux](gestion-des-flux.md)) |
| `src/synchro.rs` | [Synchronisation](synchronisation.md) : fichier partagé, trousseau, et un module par service |
| `src/fusion.rs` | Réunion des listes de deux machines |
| `src/masque.rs` | Mots masqués, cherchés dans les titres |
| `src/maj.rs` | [Mise à jour en un clic](mise-a-jour.md) |
| `src/langue.rs` | Langue de l'appli, traduction des textes ([Interface](interface.md#langues)) |
| `src/textes.rs` | Tous les textes, dans les quatre langues |
| `src/texte.rs` | HTML d'un article vers des blocs simples (titre, paragraphe, citation, liste, code) |
| `src/css.rs` | Règles [CSS des articles](interface.md#css-des-articles) écrites par l'utilisateur |
| `src/lecture.rs` | Affichage des blocs : liens cliquables, texte sélectionnable |
| `src/dessin.rs` | Touches, pilules, texte tronqué |
| `src/theme.rs` | Palettes et polices embarquées |
| `src/systeme.rs` | Langue du système, icône de la fenêtre, coins arrondis de Windows 11 |
| `src/icone.rs` | Dessin de l'icône, par calcul |
| `build.rs` | Met l'icône et la clé publique dans l'exécutable |
| `src/essai.rs` | Pilotage de la fenêtre pour les essais, absent de la version finale |

## Trajet d'un article

![Trajet d'un article : interface, autres threads et disque](captures/trajet-article.svg)

1. `App::actualise` répartit les flux entre six threads au plus.
2. Chaque thread appelle `reseau::lit_flux` et renvoie le résultat par un canal.
3. `App::recoit` fusionne les articles dans le cache (`modele::fusionne`). Un article déjà connu est mis à jour, jamais dupliqué.
4. À l'ouverture, `texte::blocs` convertit le HTML, et `lecture::article` le dessine.

## Fichiers de données

Dans `%APPDATA%\DotReader` sous Windows et `~/.local/share/DotReader` sous Linux. Ni l'installation, ni la mise à jour n'y touchent :

| Fichier | Contenu |
|---|---|
| `dotreader.json` | Flux, suppressions horodatées, articles lus et à lire plus tard. C'est ce contenu qui est [synchronisé](synchronisation.md). |
| `synchro.json` | Dernier état commun avec les autres machines |
| `google.json` | Clé Google, si elle a été choisie |
| `articles.json` | Cache des articles : 200 par flux, plus ceux à lire plus tard |
| `reglages.json` | Réglages propres à la machine, dont les mots masqués |
| `suivi.json` | Dernière réussite et panne de chaque flux, propre à la machine |
| `images/` | Cache des images, 200 Mo au plus |
| `copies/` | Copies de sécurité |

Chaque fichier est écrit à côté puis renommé, pour qu'une coupure ne l'abîme pas. Un fichier illisible est renommé `illisible-…`, jamais écrasé.

## Précautions

- Seuls les liens `http`, `https` et `mailto` sont ouverts.
- Un flux, une page ou une image est limité à 15 Mo, et l'imbrication du HTML à 150 niveaux.
- Une mise à jour n'est installée que si sa [signature](mise-a-jour.md) est la bonne.

Related: [Compilation et essais](compilation.md), [Interface](interface.md), [Journal des problèmes](journal-des-problemes.md)
