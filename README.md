# DotReader

Petit lecteur RSS de bureau en Rust pour Windows (Linux plus tard), de la même famille que DotPlayer : une interface d'« appareil », inspirée de Teenage Engineering et de l'esthétique Nothing.

![Liste des articles et lecture, thème sombre](docs/captures/lecture-sombre.png)

| Thème clair et confort de lecture | Gestion des flux |
|---|---|
| ![Thème clair, réglages de lecture ouverts](docs/captures/confort-clair.png) | ![Gestion des flux et des dossiers](docs/captures/gerer-les-flux.png) |

Les articles de ces captures sont inventés.

**État : étape 6 sur 7.** Le code est en ligne, la première version reste à publier. L'interface, la lecture des flux, le texte complet, les images, l'import/export OPML, l'export en Markdown et la synchronisation (Nextcloud, FTP, Google Drive) fonctionnent sous Windows. La synchronisation n'a encore été essayée qu'avec des serveurs simulés.

```powershell
cargo build --release
```

La documentation commence dans [docs/INDEX.md](docs/INDEX.md). Le dossier du projet s'ouvre aussi comme coffre Obsidian.

Les polices du dossier `polices/` sont sous licence SIL Open Font License, jointe pour chacune. Le reste est sous [licence MIT](LICENSE).
