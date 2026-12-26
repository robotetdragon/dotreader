---
title: Journal des problèmes
date: 2026-12-20
tags: [oto-reader, journal]
icon: LiBug
sources: [src/complet.rs, src/lecture.rs, src/theme.rs, src/texte.rs, src/maj.rs, .github/workflows/fabrique.yml]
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
| Un programme trop gros était coupé sans être refusé pendant la mise à jour | La lecture s'arrêtait à la limite sans le dire | On lit un octet de plus que la limite, et on refuse si elle est dépassée |
| La nouvelle version ne s'ouvre pas | Fichier illisible pour Windows | L'ancien programme est gardé jusqu'à l'ouverture du nouveau, et revient sinon |
| Un flux en panne sans article à lire devenait introuvable | Les flux vides sont masqués dans la colonne | Un clic sur « flux injoignables » les montre |
| La fabrication Linux échoue sur GitHub | `nasm` manque ; le décodeur AVIF en a besoin | Installé avant la compilation |

Related: [Architecture](architecture.md), [Interface](interface.md)
