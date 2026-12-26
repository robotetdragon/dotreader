---
title: Décisions
date: 2026-12-26
tags: [oto-reader, decision]
icon: LiScale
---

# Décisions

## Prises le 20 décembre 2026

| Sujet | Choix |
|---|---|
| Nom | Oto Reader, dossier `dotreader` |
| Thèmes | Sombre à accent corail par défaut, clair à accent orange au choix |
| Flux de départ | Next, LinuxFr.org, Korben |
| Écran à points | Retiré après la première maquette : les listes prennent toute la hauteur |
| Touches de lecture | En haut du panneau de lecture, visibles seulement au survol |
| Mise à jour disponible | « Version X disponible » et un bouton en haut à droite, toujours visibles : un message au survol passerait inaperçu |
| Remplacement de l'appli | Écrit directement plutôt qu'avec `self_update`, qui ne sait pas lancer un installateur |
| Confort de lecture | Ajout au cahier des charges : police, taille, interligne, largeur du texte, densité des listes |
| Polices | Embarquées, licence OFL : Barlow (Technique), Literata (Livre), Atkinson Hyperlegible (Lisible), IBM Plex Mono |
| Suppression d'un flux | Ses articles sauvegardés sont conservés |
| « À lire plus tard » | Nouveau nom des articles sauvegardés du cahier des charges : une seule liste |
| Copies de sécurité | Ajout au cahier des charges : une par jour, 10 gardées par machine |
| Texte complet | `dom_smoothie`, demandé automatiquement pour les extraits seulement |
| Formats d'image | `image`, `avif-decode` et `resvg` : tout en Rust, rien à installer |
| Articles lus | Masqués dans les listes, affichables par un réglage |
| Vignettes dans la liste | Affichées par défaut, masquables |
| Export Markdown | Écrit depuis les blocs affichés plutôt qu'avec `html2md` : la note contient exactement ce qu'on lit |
| Note déjà exportée | Jamais remplacée |
| Dossiers de flux | Un seul niveau ; un dossier vide disparaît |
| OPML | Lu avec `roxmltree`, plus tolérant que `opml` sur les fichiers mal formés ; écrit directement |
| Gestionnaire de flux | Ajout au cahier des charges : renommer, déplacer, repérer les flux morts |
| Services de synchro | Nextcloud, puis FTP et Google Drive ajoutés au cahier des charges ; un seul à la fois |
| Fichier de synchro | `DotReader/dotreader.json` |
| Réglages de lecture | Propres à chaque machine, car les écrans diffèrent |
| Mots de passe et jetons | Trousseau du système, avec `keyring` |
| Connexion à Nextcloud | Par le navigateur : le mot de passe principal ne passe pas par l'appli |
| FTP | `suppaftp`, chiffré par défaut ; sans chiffrement seulement si on le coche |
| Recherche de flux | Plusieurs flux sur un site : l'utilisateur choisit |
| Icône | Un point non lu et deux lignes, sur une touche claire ; choisie parmi [trois pistes](maquettes/icones.html) |
| Fabrication | GitHub Actions, avec la même chaîne Rust que sur la machine de développement ; actions épinglées par leur empreinte |
| Linux | Une archive et un script d'installation dans le dossier personnel : la mise à jour en un clic y marche sans mot de passe, ce qu'un paquet RPM ne permettrait pas |
| Mots masqués | Cherchés dans le titre seulement, en mots entiers, au pluriel près ; propres à chaque machine |
| Installateur Windows | Un MSI (WiX 5, comme Oto Player) dans Program Files ; les données restent dans `%APPDATA%\DotReader`, car une appli normale ne peut pas écrire dans Program Files |
| Noms des fichiers publiés | `dotreader-…` plutôt que `lecteur-rss-…` du cahier des charges. Fixes désormais : les versions installées les cherchent sous ces noms |
| Nom | Oto Reader depuis le 26 décembre 2026, DotReader avant. Seul le nom affiché change. Gardent l'ancien : les fichiers publiés, le dépôt, `%APPDATA%\DotReader`, le dossier de synchro `DotReader/`, l'entrée du trousseau, `dotreader.pub` et les variables `DOTREADER_…`. Sinon, les versions installées perdraient les mises à jour, les flux et la synchro |
| Avertissement de Windows | Accepté : l'éviter demande un certificat de signature de code |
| Signature | `minisign` : un petit fichier à côté de chaque fichier publié, qui contient aussi la version |
| Langues | Français, anglais, espagnol, allemand. Le français sert de clé dans le code ; un nouvel utilisateur reçoit trois flux de départ dans sa langue |
| Méthode | Maquette validée avant d'écrire et de compiler le Rust |

Les trois flux ont répondu le 20 décembre 2026 : `https://next.ink/feed/` (RSS), `https://linuxfr.org/news.atom` (Atom), `https://korben.info/feed` (RSS).

## À trancher

- **Clé Google des versions publiées.** Incluse pour tous, ou à créer par chacun. Voir [Clé Google Drive](google-drive.md).

Related: [Cahier des charges](cahier-des-charges.md), [Interface](interface.md)
