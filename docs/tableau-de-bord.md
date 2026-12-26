---
title: Tableau de bord
date: 2026-12-26
tags: [oto-reader, index, dataview]
icon: LiLayoutDashboard
---

# Tableau de bord

Vues générées par **Dataview** à partir des propriétés des notes (`tags`, `sources`, `date`). Elles se mettent à jour d'elles-mêmes quand une note change. Sur GitHub ou dans VS Code, ces blocs s'affichent comme du code ; l'[index](INDEX.md) reste la version statique.

## Toutes les notes

```dataview
TABLE WITHOUT ID file.link AS "Note", sources AS "Code couvert", date AS "Mise à jour"
FROM #oto-reader
WHERE file.name != "INDEX" AND file.name != "tableau-de-bord"
SORT file.name ASC
```

## Quel fichier de code est expliqué où

```dataview
TABLE WITHOUT ID key AS "Fichier", rows.file.link AS "Documenté dans"
FROM #oto-reader
FLATTEN sources AS source
GROUP BY source
SORT key ASC
```

## Par thème

```dataview
LIST rows.file.link
FROM #oto-reader
FLATTEN file.etags AS tag
WHERE tag != "#oto-reader"
GROUP BY tag
SORT key ASC
```

## Modifiées récemment

```dataview
TABLE WITHOUT ID file.link AS "Note", file.mtime AS "Modifiée"
FROM #oto-reader
SORT file.mtime DESC
LIMIT 5
```

Related: [Documentation Oto Reader](INDEX.md), [Avancement](avancement.md)
