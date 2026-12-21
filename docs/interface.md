---
title: Interface
date: 2026-12-20
tags: [dotreader, ui, design]
icon: LiPalette
sources: [src/app.rs, src/theme.rs, src/dessin.rs]
---

# Interface

Validée sur la [maquette interactive](maquette.html), puis écrite en Rust à l'étape 1.

## Disposition

- **Barre de titre** : nom de l'appli, heure de la dernière actualisation (un clic actualise) ou nombre de flux injoignables (un clic [les montre](gestion-des-flux.md#flux-en-panne)). À droite, une [nouvelle version](mise-a-jour.md) s'annonce avec son bouton **Mettre à jour**.
- **Flux** à gauche, avec le compteur de non lus. Un flux ou un dossier sans rien à lire est masqué, sauf s'il est choisi ; « Gérer les flux » les montre tous. Si les articles lus sont affichés, leurs flux le sont aussi. « Tous les flux » et « À lire plus tard » sont en tête.
- **Articles** au centre, du plus récent au plus ancien. La première image de l'article s'affiche à droite du titre. Un point d'accent marque les non lus. Un article qui sort par le haut quand on fait défiler la liste passe en lu, et les derniers aussi une fois arrivé au bout. Dans « À lire plus tard », seul un article ouvert passe en lu.
  Les articles lus sont masqués. Ceux qu'on vient de lire restent en place, grisés, et partent quand on clique dans la colonne des flux, qu'on actualise ou qu'on relance l'appli : la liste ne bouge pas sous la souris. « À lire plus tard » montre toujours tout. Un réglage permet d'afficher tous les articles lus.
  Les « Mots masqués » des réglages cachent les articles dont le titre les contient, sauf dans « À lire plus tard ». Ils sont comparés en mots entiers, sans tenir compte des accents, des majuscules ni du pluriel : « promo » ne masque pas « promotion ».
  « Tout marquer lu », dans la barre du haut, marque la liste affichée : tous les flux, un dossier ou un flux. « Annuler » reste affiché 7 secondes. Un défilement qui marque 10 articles ou plus propose « Annuler » pendant 7 secondes. Un article remis en non lu à la main n'est plus repris par le défilement jusqu'à la fermeture de l'appli. Au survol, un marque-page garde l'article pour plus tard sans l'ouvrir ; il reste visible sur les articles gardés.
- **Lecture** à droite, sur toute la hauteur, sans aucune commande visible par défaut.
- **Colonnes redimensionnables** : on glisse l'espace entre deux colonnes pour élargir celle de gauche (flux 160 à 480 px, articles 220 à 900 px). La largeur est gardée en part de la fenêtre et suit donc ses changements de taille. Tirée bien en deçà de son minimum, une colonne se replie et ne laisse qu'un trait : un clic dessus la rouvre. Un double clic sur l'espace rend la largeur automatique. La lecture garde toujours au moins 360 px ; quand la place manque, la liste rétrécit d'abord, puis les flux.

Un flux se supprime seulement dans « Gérer les flux », pour éviter un clic malheureux. Le nombre de flux morts n'apparaît qu'au survol de ce bouton. Les réglages s'ouvrent à la place de la lecture, avec le numéro de version en haut à droite.

## Lecture épurée

- Les touches apparaissent quand la souris entre dans les 64 premiers pixels du panneau. Elles disparaissent 350 ms après le départ de la souris. Un petit trait gris rappelle leur présence.
- Elles se posent dans la marge du haut : le texte ne bouge pas.
- **Lecture seule** (F) masque les flux et la liste.
- Un fin trait d'accent en haut du panneau montre la progression dans l'article.
- Le texte est centré, un peu moins contrasté que le titre. Intertitres, citations et liens gardent leur forme.
- Les barres de défilement n'apparaissent qu'au survol.

## Confort de lecture

La touche **Aa** ouvre un tiroir au-dessus de l'article. Chaque réglage s'applique tout de suite et reste mémorisé.

| Réglage | Choix | Par défaut |
|---|---|---|
| Police de l'article | Technique, Livre (à empattements), Lisible (lettres bien distinctes) | Technique |
| Taille du texte | 13 à 26 px | 17 px |
| Interligne | Serré 1,4 ; Normal 1,6 ; Aéré 1,85 | Normal |
| Largeur du texte | Étroite 460 px ; Normale 560 px ; Large 760 px | Normale |
| Densité des listes | Compacte (titre sur une ligne), Normale, Aérée | Normale |

La densité règle les flux et les articles. Un lien rétablit les réglages d'origine.

## Couleurs

| Thème | Boîtier | Accent |
|---|---|---|
| **Sombre** (par défaut) | noir `#000000` | corail `#FF6B52` |
| **Clair** | gris `#E9E9E6`, touches blanches avec ombre portée | orange `#FF4F00` |

Les palettes partent de `theme.rs` de DotPlayer. Le texte secondaire du thème clair est plus foncé (`#66665F` au lieu de `#8C8C86`) pour rester lisible en petit.

## Raccourcis

| Touche | Action |
|---|---|
| J | article suivant |
| K | article précédent |
| Entrée | ouvrir dans le navigateur |
| Maj + A | tout marquer comme lu |
| U | remettre l'article en non lu, ou en lu |
| E | [exporter en Markdown](export-markdown.md) |
| S | lire plus tard, ou retirer l'article |
| + / − | agrandir ou réduire le texte |
| Espace | descendre d'une page, puis article suivant à la fin |
| Molette, au bout de l'article | article suivant, marqué lu. L'élan s'arrête au bout : il faut un nouveau geste |
| Maj + Espace | remonter d'une page |
| F | lecture seule |
| A | ouvrir le tiroir Aa |
| R | actualiser les flux |
| Échap | fermer le tiroir Aa, puis quitter la lecture seule |

## Langues

Français, anglais, espagnol, allemand. Au premier lancement, DotReader prend la langue du système, ou l'anglais s'il ne la connaît pas. Le choix fait dans les réglages reste sur cette machine.

- Le texte français sert de clé : `tr("Réglages")`, ou `f!("{} flux ajoutés", n)` quand il contient une valeur.
- `src/textes.rs` donne les quatre versions de chaque texte. Un test échoue si un texte passé à `tr` ou `f!` n'y est pas.
- Les pannes naissent et s'enregistrent en français, car `suivi.rs` reconnaît certaines d'entre elles. `langue::erreur` les traduit au moment de les afficher.
- Pour une langue de plus : une colonne dans `textes.rs`, une ligne dans `Langue`, et ses flux de départ dans `modele.rs`.

Related: [Cahier des charges](cahier-des-charges.md), [Décisions](decisions.md)
