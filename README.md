# Oto Reader

[![Dernière version](https://img.shields.io/github/v/release/robotetdragon/dotreader?label=version&color=FF6B52)](https://github.com/robotetdragon/dotreader/releases/latest)

Petit lecteur RSS de bureau en Rust pour Windows et Linux, de la même famille qu'Oto Player : une interface d'« appareil », sobre et faite pour lire.

![Liste des articles et lecture, thème sombre](docs/captures/lecture-sombre.png)

**[Télécharger l'installateur pour Windows](https://github.com/robotetdragon/dotreader/releases/latest/download/dotreader-windows.msi)**, ou la [version sans installation](https://github.com/robotetdragon/dotreader/releases/latest/download/dotreader-windows.zip).

**[Télécharger l'archive pour Linux](https://github.com/robotetdragon/dotreader/releases/latest/download/dotreader-linux.tar.gz)** (Fedora 40, Ubuntu 24.04 ou plus récents). Extrais-la, puis lance `sh dotreader/installe.sh` : Oto Reader s'ajoute au menu des applications, sans droits administrateur.

Oto Reader parle français, anglais, espagnol et allemand. Il suit la langue du système, et les réglages permettent d'en changer.

Windows peut afficher un avertissement, car l'appli n'a pas de certificat payant : « Informations complémentaires », puis « Exécuter quand même ».

| Thème clair et confort de lecture | Gestion des flux |
|---|---|
| ![Thème clair, réglages de lecture ouverts](docs/captures/confort-clair.png) | ![Gestion des flux et des dossiers](docs/captures/gerer-les-flux.png) |

Les articles de ces captures sont inventés.

**État : les sept étapes prévues sont faites.** Depuis la 0.1.3, Oto Reader signale les nouvelles versions et s'installe en un clic. L'interface, la lecture des flux, le texte complet, les images, l'import/export OPML, l'export en Markdown et la synchronisation (Nextcloud, FTP, Google Drive) fonctionnent sous Windows et Linux. La synchronisation n'a encore été essayée qu'avec des serveurs simulés.

```powershell
cargo build --release
```

La documentation commence dans [docs/INDEX.md](docs/INDEX.md). Le dossier du projet s'ouvre aussi comme coffre Obsidian.

Les polices du dossier `polices/` sont sous licence SIL Open Font License, jointe pour chacune. Le reste est sous [licence MIT](LICENSE).
