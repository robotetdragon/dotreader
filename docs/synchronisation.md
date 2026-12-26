---
title: Synchronisation
date: 2026-12-20
tags: [oto-reader, synchro]
icon: LiRefreshCw
sources: [src/synchro.rs, src/synchro/nextcloud.rs, src/synchro/ftp.rs, src/synchro/drive.rs, src/fusion.rs, src/app/liaison.rs]
---

# Synchronisation

Chaque machine lit et complète un même fichier, `dotreader.json`, rangé sur un service au choix. On relie un service dans les réglages, « Synchronisation ». Un seul à la fois.

| Service | Connexion | Emplacement |
|---|---|---|
| Nextcloud | Accord donné dans le navigateur, qui crée un accès propre à Oto Reader | dossier `Oto Reader` |
| FTP | Adresse, identifiant, mot de passe. Chiffrée, sauf si on coche le contraire | dossier `Oto Reader`, dans le dossier indiqué |
| Google Drive | Accord donné dans le navigateur, avec une [clé Google](google-drive.md) | racine du Drive |

Les mots de passe et jetons sont dans le trousseau du système, jamais dans un fichier.

## Ce qui est partagé

- les flux, leurs noms, leurs dossiers et leur ordre ;
- les articles lus ;
- les articles à lire plus tard, avec titre et lien pour les retrouver même s'ils ont quitté le flux.

Le texte des articles est téléchargé par chaque machine. Les réglages de lecture restent propres à chacune.

## Quand

Au démarrage, à chaque actualisation, 20 secondes après un changement, quand on revient dans l'appli (au plus une fois toutes les 30 secondes), et à la fermeture. Quand on quitte la fenêtre, les changements en attente partent tout de suite. Sans réseau, tout continue de marcher et part à la synchro suivante.

## Règles de fusion

- Lu sur une machine, lu partout.
- Un article remis en non lu l'est sur toutes les machines, sauf s'il a été relu ailleurs ensuite : le geste le plus récent l'emporte.
- Un flux ajouté apparaît partout. Une suppression l'emporte seulement sur un ajout plus ancien.
- Nom, dossier et ordre : le changement fait depuis la dernière synchro l'emporte.
- Un retrait de « À lire plus tard » est noté à part. Si deux machines écrivent au même instant, un article retiré peut revenir, mais aucun ne se perd.
- Articles lus et retraits sont oubliés après 180 jours, si l'article n'est plus dans la liste.

Un fichier partagé illisible, ou écrit par une version plus récente, n'est jamais remplacé.

## Limites

- FTP : le certificat du serveur doit être reconnu. Ceux qu'on fabrique soi-même, fréquents sur les NAS, sont refusés. SFTP et le port 990 ne sont pas pris en charge.
- Déconnecter Google Drive efface l'accès de cette machine seulement. Le retirer chez Google couperait toutes les machines.
- Essayé avec des serveurs simulés sur la machine de développement, pas encore avec un vrai compte.

Related: [Google Drive](google-drive.md), [Architecture](architecture.md), [Copies de sécurité](copies-de-securite.md), [Décisions](decisions.md)
