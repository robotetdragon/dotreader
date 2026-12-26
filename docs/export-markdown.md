---
title: Export en Markdown
date: 2026-12-20
tags: [oto-reader, export, obsidian]
icon: LiFileDown
sources: [src/note.rs, src/app.rs]
---

# Export en Markdown

La touche « Exporter » (ou **E**) enregistre l'article ouvert en fichier `.md`, prêt pour un coffre Obsidian.

- Le dossier est demandé au premier export, puis retenu. Il se change dans les réglages, « Articles exportés ».
- Si le dossier a disparu, il est redemandé : rien n'est recréé ailleurs.
- L'export attend l'arrivée du texte complet. Il reprend la version affichée, texte complet ou texte du flux.

## Contenu

```markdown
---
title: "Titre de l'article"
source: "Nom du flux"
url: "https://…"
date: 2026-12-20
---

Texte, avec intertitres, listes, citations, liens, code et images.
```

- Le titre n'est pas répété dans le texte : Obsidian affiche déjà le nom du fichier.
- Les images restent des liens vers le site : elles demandent une connexion et disparaissent si le site les retire.
- Les caractères du texte que Markdown ou Obsidian prendrait pour une mise en forme (`#`, `*`, `$`, `[`…) sont neutralisés.

## Nom du fichier

C'est le titre, sans les caractères refusés par Windows ou par les liens d'Obsidian, coupé à 140 caractères.

Une note existante n'est jamais remplacée, pour ne pas perdre des annotations. Le même article n'est pas exporté deux fois (reconnu à sa ligne `url`) ; un autre article au même titre reçoit un numéro. Pour refaire un export, supprime d'abord la note.

Related: [Lecture intégrée](lecture-integree.md), [Interface](interface.md), [Architecture](architecture.md)
