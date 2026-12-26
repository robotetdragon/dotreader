---
title: Avancement
date: 2026-12-20
tags: [oto-reader, suivi]
icon: LiListChecks
---

# Avancement

- [x] Dossier et coffre
- [x] Maquette interactive
- [x] Maquette validée
- [x] 1. Interface et lecture des flux en local (vérifiée sous Windows ; s'ouvre sous Fedora et Ubuntu, pas encore essayée sur le ThinkPad)
- [x] Ajout : copies de sécurité automatiques et restauration
- [x] Ajout : « À lire plus tard » depuis la liste
- [x] 2. Lecture intégrée : texte complet et images
- [x] Ajout : dossiers de flux
- [x] Ajout : vignettes dans les listes, AVIF, SVG et images animées
- [x] Ajout : gestionnaire de flux et flux morts
- [x] 3. Import et export OPML
- [x] 4. Sauvegarde et export Markdown
- [x] 5. Synchro WebDAV (Nextcloud simulé, à vérifier avec un vrai compte)
- [x] Ajout : synchro par FTP et Google Drive (serveurs simulés)
- [x] Ajout : recherche de tous les flux d'un site
- [x] Ajout : les articles passent en lu quand on fait défiler la liste
- [x] Ajout : au bout d'un article, la molette passe au suivant
- [x] Ajout : articles lus masqués dans la liste
- [x] Ajout : remettre en non lu, annuler un long défilement
- [x] Ajout : tout marquer comme lu
- [x] Ajout : encarts publicitaires retirés des articles
- [x] Ajout : installateur Windows
- [x] 6. GitHub Action et Releases : Windows et Linux, signées depuis la 0.1.3 ([marche à suivre](publication.md))
- [x] Ajout : articles masqués par mots-clés, liste des flux en panne
- [x] Ajout : flux vides masqués dans la colonne
- [x] Ajout : colonnes redimensionnables, qui se replient (0.2.1)
- [x] Ajout : synchronisation au retour sur l'appli (0.2.1)
- [x] 7. Mise à jour en un clic : réussie en vrai sous Windows, de la 0.1.3 à la 0.1.4
- [x] Ajout : quatre langues, français, anglais, espagnol et allemand
- [x] Fiabilité (0.3.0) : une seule fenêtre à la fois, écritures retentées après un échec, fichier inaccessible jamais écrasé, état lu / non lu gardé après une restauration avec synchro, téléchargement limité à 60 s, vignettes ratées redemandées, OPML en ISO-8859-1
- [x] Ajout : CSS des articles, menu en bas de la colonne des flux, design system commun avec Oto Player (0.3.0)
- [x] Ajout : barre de lecture en molettes, curseur de largeur du texte, clics des commandes sous Windows (0.4.0)
- [x] DotReader devient Oto Reader (non publié)

## Versions publiées

| Version | Nouveautés |
|---|---|
| 0.1.1 | Première version publiée, pour Windows. Tout marquer comme lu |
| 0.1.3 | Linux, mots masqués, flux en panne, flux vides masqués. Première version signée, qui cherche les suivantes |
| 0.1.4 | Aucune : sert à essayer la mise à jour en un clic |
| 0.2.0 | Quatre langues : français, anglais, espagnol et allemand |
| 0.2.1 | Colonnes redimensionnables qui se replient, synchronisation au retour sur l'appli |
| 0.3.0 | CSS des articles, menu en bas de la colonne des flux, icônes et textes retouchés, données plus sûres |
| 0.4.0 | Molettes et sélecteurs dans la barre de lecture, curseur de largeur du texte, petits clics sous Windows |

La 0.1.2 n'a pas été publiée.

## À vérifier en vrai

- La synchronisation avec un vrai compte Nextcloud.
- Oto Reader sur le ThinkPad sous Fedora, mise à jour comprise.
- Les textes anglais, espagnols et allemands, à faire relire par des personnes dont c'est la langue.

## Idées proposées, pas décidées

- Rechercher un article dans les titres et les textes.
- Regrouper les articles de plusieurs sites sur une même actualité.
- Rouvrir un long article là où il a été quitté.
- Un certificat de signature de code, pour que Windows n'affiche plus d'avertissement.

Related: [Cahier des charges](cahier-des-charges.md), [Décisions](decisions.md)
