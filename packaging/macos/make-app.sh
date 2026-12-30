#!/usr/bin/env bash
# Build "Zanbaq.app" around a program and zip it for release.
# Usage: packaging/macos/make-app.sh PROGRAM VERSION OUTDIR
set -euo pipefail
program=$1
version=$2
out=$3
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
app="$work/Zanbaq.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$program" "$app/Contents/MacOS/zanbaq"
chmod 755 "$app/Contents/MacOS/zanbaq"
cp "$root/assets/Zanbaq.icns" "$app/Contents/Resources/Zanbaq.icns"
cp "$root/LICENSE" "$root/THIRD-PARTY-LICENSES.txt" "$app/Contents/Resources/"
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
# A local (ad-hoc) signature so the app runs on Apple silicon.
codesign --force --deep --sign - "$app"
mkdir -p "$out"
ditto -c -k --sequesterRsrc --keepParent "$app" "$out/Zanbaq-$version-macos-universal.zip"
rm -rf "$work"
echo "$out/Zanbaq-$version-macos-universal.zip"
