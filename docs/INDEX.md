---
title: Documentation Oto Reader
date: 2026-12-20
tags: [oto-reader, index]
icon: LiBookOpen
---

# Documentation Oto Reader

Oto Reader est un lecteur RSS de bureau en Rust, synchronisé entre machines par un simple fichier sur Nextcloud, un serveur FTP ou Google Drive. Il est publié pour Windows et Linux. Les sept étapes du cahier des charges sont faites ; l'[avancement](avancement.md) dit ce qu'il reste à vérifier en vrai.

## Comprendre

- [Cahier des charges](cahier-des-charges.md) : à lire en premier. Les fonctions attendues et l'ordre de développement. Le [document de départ](archives/lecteur-rss-cahier-des-charges.md) est gardé tel quel.
- [Décisions](decisions.md) : ce qui a été tranché, et ce qui reste à trancher.
- [Interface](interface.md) : disposition, couleurs, raccourcis. Pour toucher à l'apparence.
- [Architecture](architecture.md) : les modules, le trajet d'un article, les fichiers de données.
- [Lecture intégrée](lecture-integree.md) : texte complet et images.
- [Gestion des flux](gestion-des-flux.md) : organiser ses flux et repérer les morts.
- [Export en Markdown](export-markdown.md) : ce que contient une note exportée et où elle va.
- [Synchronisation](synchronisation.md) : relier ses machines, et comment leurs listes sont réunies.
- [Clé Google Drive](google-drive.md) : à suivre une fois, avant de relier Google Drive.
- [Mise à jour en un clic](mise-a-jour.md) : comment une nouvelle version est vérifiée et installée.
- [Copies de sécurité](copies-de-securite.md) : ce qui est copié, quand, et comment restaurer.
- [Maquette interactive](maquettes/maquette.html) : l'interface cliquable, dans un navigateur ou dans Obsidian avec HTML Reader.
- [Trois pistes d'icône](maquettes/icones.html) : celles proposées, la troisième a été retenue.

## Suivre

- [Compilation et essais](compilation.md) : construire l'appli et la piloter pour la tester.
- [Publication](publication.md) : la clé de signature, l'installateur, l'archive Linux, et comment sortir une version.
- [Journal des problèmes](journal-des-problemes.md) : causes et corrections, à lire avant de simplifier.
- [Avancement](avancement.md) : les étapes faites et à faire.
- [Tableau de bord](tableau-de-bord.md) : vues Dataview, dans Obsidian seulement.

Up: [README du projet](../README.md)
