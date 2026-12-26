---
title: Mise à jour en un clic
date: 2026-12-20
tags: [oto-reader, mise-a-jour, securite]
icon: LiDownload
sources: [src/maj.rs, build.rs, src/app.rs]
---

# Mise à jour en un clic

Au démarrage, Oto Reader demande à GitHub la dernière version publiée : une seule requête, sans compte. S'il y en a une plus récente, « Version X disponible » et **Mettre à jour** apparaissent en haut à droite. Rien ne s'installe sans ce clic.

Le réglage « Nouvelles versions » permet de ne plus chercher.

## Après le clic

1. Oto Reader télécharge le fichier qui convient : l'installateur s'il est dans Program Files, sinon l'archive. Sous Linux, seulement si le programme est dans le dossier personnel.
2. Il vérifie la signature, puis se ferme en enregistrant tout.
3. Une copie de lui, dans le dossier temporaire, attend cette fermeture et vérifie le fichier une seconde fois.
4. Elle installe la nouvelle version et rouvre Oto Reader, qui confirme le résultat.

Dans Program Files, Windows demande l'autorisation administrateur. En cas de refus, l'ancienne version se rouvre et le dit.

## Ce qui est refusé

- Un fichier modifié, ou signé avec une autre clé.
- Un ancien fichier présenté comme une nouvelle version : le nom et la version sont signés aussi.
- Une version publiée sans signature : elle n'est même pas proposée.

Pendant l'installation, le fichier vérifié est verrouillé : un autre programme ne peut pas l'échanger.

Avec l'archive, l'ancien programme est gardé jusqu'à l'ouverture du nouveau. Il revient si Windows ne peut pas l'ouvrir.

## La clé

`build.rs` place la clé publique `dotreader.pub` dans l'appli. Sans ce fichier, Oto Reader ne cherche pas de version et le réglage est masqué. Voir [Publication](publication.md).

La 0.1.3 est la première à contenir la clé : elle s'installe à la main, les suivantes arrivent en un clic.

## Essayé

Avec un faux serveur de versions et des clés jetables, signées par le même `minisign` que GitHub : remplacement complet par l'archive (Windows et Linux), mauvaise clé, ancien fichier, programme illisible.

En vrai, le 20 décembre 2026 : de la 0.1.3 à la 0.1.4 par l'installateur Windows, depuis GitHub.

Related: [Publication](publication.md), [Architecture](architecture.md), [Décisions](decisions.md)
