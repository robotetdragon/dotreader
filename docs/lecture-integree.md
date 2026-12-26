---
title: Lecture intégrée
date: 2026-12-20
tags: [oto-reader, lecture, images]
icon: LiBookOpen
sources: [src/complet.rs, src/images.rs, src/formats.rs, src/texte.rs, src/lecture.rs]
---

# Lecture intégrée

## Texte complet

Quand un flux ne donne qu'un extrait, Oto Reader télécharge la page de l'article et en garde le texte, avec la bibliothèque `dom_smoothie` (un portage de Readability, le mode lecture de Firefox).

- **Déclenchement** : le texte du flux fait moins de 2000 lettres, ou finit par « … » ou « Lire la suite ». La page n'est demandée qu'après 0,4 seconde sur l'article.
- **Contrôle** : la page n'est gardée que si elle donne au moins 20 % de texte en plus et parle du même sujet. Cela écarte les murs de cookies et les pages d'abonnement.
- **Flux déjà entier** : si l'article s'arrête au même endroit que le flux, le flux est gardé, car la page n'ajoute que des liens.
- **Chapeau** : si le site le met hors de l'article, celui du flux est remis en tête.
- **Choix** : un bouton en bas d'article revient au texte du flux, ou demande le texte complet d'un long article.

Le texte complet est rangé dans `articles.json` (champ `complet`), et inclus dans les copies de sécurité pour les articles à lire plus tard.

> [!NOTE]
> Oto Reader lit la page publique, sans contourner les abonnements.

## Images

- Elles sont demandées un peu avant d'être visibles, et gardées dans `images/` du dossier de données.
- Le cache est limité à 200 Mo. Les images des articles à lire plus tard ne sont jamais effacées.
- Formats : PNG, JPEG, WebP, AVIF, SVG, GIF et BMP. Les GIF, WebP et PNG animés bougent.
- Une animation trop lourde (plus de 96 Mo en mémoire) est réduite, puis écourtée.
- Un SVG ne peut pas lire les fichiers du disque. Une formule dessinée dans la page elle-même est remplacée par sa description.
- Les pixels espions, émojis et doublons sont écartés.
- Une image transparente reçoit un fond clair ou sombre pour rester lisible.
- Un clic ouvre l'image, ou son lien, dans le navigateur. Une vidéo intégrée devient un lien.
- Les réglages permettent de les masquer : elles ne sont alors plus téléchargées à l'ouverture d'un article.

## Ce qui est retiré du texte

`parasite`, dans `src/texte.rs`, écarte ce que les sites ajoutent à leurs articles :

- les encarts courts qui portent « Sponsorisé » ou « Publicité », seul sur sa ligne ;
- quelques phrases connues : note de confidentialité des vidéos, « La suite après la publicité », liens EPUB et Atom de LinuxFr, appel à installer Numerama ;
- les images du thème du site (`/wp-content/themes/`).

Un paragraphe qui parle de publicité reste, et un article entièrement sponsorisé aussi. Les mentions de liens affiliés sont gardées : elles informent le lecteur. Les exports en Markdown profitent du même tri.

Essayé sur 411 textes réels le 20 décembre 2026 : rien d'utile n'a disparu.

## Vignettes des listes

La première image de chaque article s'affiche à droite de son titre, en 34, 56 ou 72 points selon la densité.

- Seules les vignettes à l'écran sont téléchargées. Elles partagent le cache des images.
- Un article sans image, ou dont l'image est cassée, garde toute la largeur pour son titre.
- La vignette d'un article lu s'efface un peu.
- Un réglage à part permet de les masquer.

Related: [Architecture](architecture.md), [Gestion des flux](gestion-des-flux.md), [Interface](interface.md)
