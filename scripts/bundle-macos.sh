#!/usr/bin/env bash
set -euo pipefail

if [ $# -ne 3 ]; then
  echo "usage: scripts/bundle-macos.sh BINARY VERSION OUT.zip" >&2
  exit 2
fi
bin="$1"
version="$2"
out="$3"
here="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
app="$work/Daub.app"

mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/daub"
chmod 755 "$app/Contents/MacOS/daub"
(cd "$here" && cargo run --locked -q -p daub-core --example iconset -- "$work/Daub.iconset" >/dev/null)
iconutil -c icns "$work/Daub.iconset" -o "$app/Contents/Resources/Daub.icns"
sed "s/@VERSION@/$version/g" "$here/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" >/dev/null
printf 'APPL????' > "$app/Contents/PkgInfo"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"

case "$out" in
  /*) dest="$out" ;;
  *) dest="$PWD/$out" ;;
esac
rm -f "$dest"
(cd "$work" && ditto -c -k --keepParent Daub.app "$dest")
echo "$dest"
