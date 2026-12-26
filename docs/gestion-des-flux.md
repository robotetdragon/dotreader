---
title: Gestion des flux
date: 2026-12-20
tags: [oto-reader, flux]
icon: LiListChecks
sources: [src/suivi.rs, src/recherche.rs, src/app/trouves.rs, src/opml.rs, src/app.rs]
---

# Gestion des flux

« Gérer les flux » montre chaque flux avec son dernier article et son état. On peut renommer, déplacer, réessayer et supprimer, avec « Annuler » pendant 7 secondes.

## Ajouter sans connaître l'adresse du flux

« Ajouter un flux » accepte l'adresse d'un site ou de n'importe laquelle de ses pages. Oto Reader cherche alors :

1. les flux annoncés par la page et par l'accueil ;
2. les liens qui parlent de flux ou de RSS, et les pages « Nos flux RSS » ;
3. si rien n'est trouvé, les adresses habituelles (`/feed`, `/rss.xml`…).

Un seul flux trouvé est ajouté aussitôt. S'il y en a plusieurs, jusqu'à 40, une liste permet de les cocher. La recherche s'arrête d'elle-même après 25 secondes environ.

Certains sites refusent les programmes (erreur 403) ou n'ont pas de flux : la fenêtre le dit.

## Dossiers

« Ranger », sur la ligne d'un flux, le place dans un dossier existant ou nouveau.

- Dans la colonne de gauche, un clic sur le nom du dossier montre tous ses articles ; la flèche le replie ou le déplie. Les flux et dossiers sans article à lire y sont masqués.
- Les flux sans dossier viennent toujours en premier.
- Les flèches déplacent un dossier entier, ou un flux à l'intérieur du sien.
- Renommer un dossier comme un autre les réunit.
- Supprimer un dossier garde ses flux, avec « Annuler » pendant 7 secondes.
- Un dossier existe tant qu'il contient un flux, et il n'y a qu'un niveau.
- Un flux ajouté pendant qu'un dossier est affiché y entre directement.

Le dossier est enregistré avec le flux dans `dotreader.json` ; l'état replié reste propre à chaque machine, dans `reglages.json`.

## Importer et exporter

Les deux boutons en haut de la page échangent la liste avec les autres lecteurs RSS, au format OPML.

- **Importer** ajoute les flux du fichier à la suite. Ceux déjà suivis sont ignorés, même si l'adresse diffère par `http`/`https` ou le `/` final. « Annuler » retire tout l'import pendant 7 secondes.
- Les dossiers du fichier sont repris. S'ils sont imbriqués, chaque flux va dans le plus proche.
- **Exporter** enregistre les noms, adresses et dossiers des flux. Les articles et l'état lu n'y sont pas ; pour eux, voir [Copies de sécurité](copies-de-securite.md).

## Flux en panne

Quand des flux ne répondent pas, la barre du haut dit combien. Un clic dessus ouvre le filtre « En panne », avec l'erreur de chacun et « Tout réessayer ». Le filtre disparaît quand tout répond.

## Flux morts

Le filtre « Morts » et le compteur affiché à côté de « Gérer les flux », dans le menu, retiennent :

| Cas | Règle |
|---|---|
| Adresse disparue | le site répond 404 ou 410 |
| Ne répond plus | en erreur depuis au moins 3 jours |
| Ne publie plus | dernier article vieux d'au moins 6 mois, ou flux vide |

Une erreur plus récente est affichée (« Ne répond pas »), mais le flux n'est pas compté mort. Si tous les flux échouent en même temps, c'est sans doute la connexion : rien n'est retenu contre eux.

L'état est gardé dans `suivi.json`, propre à chaque machine.

Related: [Architecture](architecture.md), [Interface](interface.md), [Lecture intégrée](lecture-integree.md)
