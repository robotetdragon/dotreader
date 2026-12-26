---
title: Clé Google Drive
date: 2026-12-20
tags: [oto-reader, synchro, google]
icon: LiKeyRound
sources: [src/synchro/drive.rs]
---

# Clé Google Drive

Google demande à chaque application d'avoir sa propre clé. Elle est gratuite et se crée une seule fois. Les noms des menus peuvent changer un peu.

1. Ouvre [console.cloud.google.com](https://console.cloud.google.com) et crée un projet, par exemple « Oto Reader ».
2. Cherche « Google Drive API » et active-la.
3. Ouvre « Google Auth Platform ». Donne un nom et ton adresse, et choisis le public « Externe ».
4. Dans « Audience », publie l'application. Laissée en test, Google coupe l'accès au bout de 7 jours.
5. Dans « Clients », crée un client de type **Application de bureau**, puis télécharge son fichier JSON.
6. Dans Oto Reader : Réglages, « Google Drive », « Choisir la clé », et prends ce fichier.

Pour une autre machine, reprends le même fichier : avec une autre clé, Oto Reader ne verrait pas le fichier déjà partagé.

Oto Reader demande l'accès `drive.file` : il ne voit que le fichier qu'il a créé, pas le reste du Drive.

## Pour les versions publiées

La clé peut être incluse à la compilation avec les variables `DOTREADER_GOOGLE_ID` et `DOTREADER_GOOGLE_SECRET`. L'utilisateur n'a alors rien à créer.

Related: [Synchronisation](synchronisation.md), [Compilation et essais](compilation.md)
