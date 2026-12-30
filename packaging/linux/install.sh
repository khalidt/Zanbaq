#!/usr/bin/env sh
# Install Zanbaq for the current user (no administrator rights needed).
# Run from the unpacked release folder: ./install.sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/512x512/apps"
mkdir -p "$bin" "$apps" "$icons"
install -m 755 "$here/zanbaq" "$bin/zanbaq"
install -m 644 "$here/zanbaq.png" "$icons/zanbaq.png"
sed "s|^Exec=zanbaq|Exec=$bin/zanbaq|" "$here/zanbaq.desktop" > "$apps/zanbaq.desktop"
echo "Installed Zanbaq to $bin/zanbaq"
echo "It is also in your applications menu."
