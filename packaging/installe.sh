#!/bin/sh
# Installe Oto Reader pour l'utilisateur actuel, sans droits administrateur.
# « sh installe.sh --retire » le désinstalle. Les flux et réglages, dans ~/.local/share/DotReader, ne sont jamais touchés.
set -eu
ici=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
donnees=${XDG_DATA_HOME:-$HOME/.local/share}
programme=$HOME/.local/bin/dotreader
icone=$donnees/icons/hicolor/256x256/apps/dotreader.png
menu=$donnees/applications/dotreader.desktop

if [ "${1:-}" = "--retire" ]; then
    rm -f -- "$programme" "$icone" "$menu"
    echo "Oto Reader est désinstallé. Tes flux et réglages sont gardés dans $donnees/DotReader."
    exit 0
fi

mkdir -p "$(dirname "$programme")" "$(dirname "$icone")" "$(dirname "$menu")"
# à côté puis à la place : un Oto Reader ouvert ne gêne pas
cp "$ici/dotreader" "$programme.neuf"
chmod 755 "$programme.neuf"
mv -f "$programme.neuf" "$programme"
cp "$ici/dotreader.png" "$icone"
cat > "$menu" <<FIN
[Desktop Entry]
Type=Application
Name=Oto Reader
Comment=RSS reader
Comment[fr]=Lecteur RSS
Comment[es]=Lector de RSS
Comment[de]=RSS-Reader
Exec="$programme"
Icon=$icone
Terminal=false
Categories=Network;News;
StartupWMClass=dotreader
FIN
echo "Oto Reader est installé. Il est dans le menu des applications."
