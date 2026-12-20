---
title: Journal des problèmes
date: 2026-12-20
tags: [dotreader, journal]
icon: LiBug
sources: [src/complet.rs, src/lecture.rs, src/theme.rs, src/texte.rs]
---

# Journal des problèmes

À lire avant de simplifier un contournement.

| Problème | Cause | Correction |
|---|---|---|
| Trait des liens loin du texte | egui souligne en bas de l'interligne | `souligne` trace sous la ligne de base |
| Code trop haut dans une phrase | egui aligne le bas des lettres, pas la ligne de base | L'interligne du code est réduit de l'écart entre les deux polices |
| Espacement différent après un changement de thème | egui garde un style par thème | `all_styles_mut` règle les deux |
| « nᵒ » affiché en carré | Lettre absente des polices | Remplacée par « º », et polices du système en repli |
| Chapeau perdu dans le texte complet | Certains sites (Ars Technica, Clubic) le sortent de l'article | `debut_manquant` remet celui du flux |
| Article entier remplacé par une page plus bavarde | Les liens de navigation gonflaient le texte (Korben) | `deja_entier` garde le flux |
| Le texte saute quand une image arrive au-dessus | Sa hauteur n'était pas connue d'avance | Le défilement est corrigé de la différence |

Related: [Architecture](architecture.md), [Interface](interface.md)
