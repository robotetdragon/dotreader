---
title: Copies de sécurité
date: 2026-12-20
tags: [oto-reader, donnees, securite]
icon: LiArchiveRestore
sources: [src/copies.rs]
---

# Copies de sécurité

Une copie par jour, au démarrage ou pendant une actualisation, dans `copies/` du dossier de données. Le dossier se change dans les réglages : un dossier Nextcloud protège aussi d'une panne du disque.

Chaque copie est un fichier `dotreader-copie-<machine>-<date>-<heure>.json` qui contient :

- les flux, les articles lus et la liste « À lire plus tard » ;
- le texte des articles à lire plus tard ;
- les réglages.

Les autres articles n'y sont pas : ils se retéléchargent.

## Règles

- Les 10 dernières copies de chaque machine sont gardées. Seuls les fichiers qui portent exactement ce nom sont effacés.
- Restaurer demande une confirmation, et copie d'abord l'état actuel.
- La restauration remplace les flux, les lus, « À lire plus tard » et les réglages. Elle garde la taille de la fenêtre et le dossier des copies.
- Les différences sont datées, pour que la [synchro](synchronisation.md) ne les annule pas.
- Si `dotreader.json` est abîmé, la dernière copie lisible est reprise au démarrage. Le fichier abîmé est mis de côté.
- Un dossier choisi qui a disparu donne un message, il n'est pas recréé.

> [!WARNING]
> Les copies ne sont pas chiffrées. Une adresse de flux avec une clé privée y est en clair.

Related: [Architecture](architecture.md), [Décisions](decisions.md)
