#!/bin/bash
# Prépare l'archive publiée pour Linux : archive-linux.sh <programme> <archive.tar.gz>
set -euo pipefail
racine=$(cd "$(dirname "$0")/.." && pwd)
paquet=$(mktemp -d)
trap 'rm -rf "$paquet"' EXIT
d=$paquet/dotreader
mkdir -p "$d/licences-polices"
install -m 755 "$1" "$d/dotreader"
install -m 755 "$racine/packaging/installe.sh" "$d/installe.sh"
install -m 644 "$racine/packaging/dotreader.png" "$d/dotreader.png"
install -m 644 "$racine/LICENSE" "$d/LICENSE.txt"
install -m 644 "$racine"/polices/OFL-*.txt "$d/licences-polices/"
tar -C "$paquet" --owner=0 --group=0 --numeric-owner -czf "$2" dotreader
