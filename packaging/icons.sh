#!/usr/bin/env bash
# Regenerate the shipped tokapen icons from a single full-bleed tile.
# Needs librsvg, Cargo and (for the Mac bundle and final manifest) iconutil.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
DIR="$ROOT/assets/app-icon"
SVG="$DIR/photocraft.svg"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

grep -q 'viewBox="7 7 226 226"' "$SVG" || { echo "unexpected tokapen tile bounds" >&2; exit 1; }
render() { rsvg-convert -w "$2" -h "$2" -o "$3" "$1"; }
padded() { sed "s/viewBox=\"7 7 226 226\"/viewBox=\"$1\"/" "$SVG" >"$TMP/$2.svg"; }

# Keep the original grid ratios: 824/1024 on macOS and extra breathing room on Nightly.
padded "-20.5 -20.5 281 281" mac
padded "-4.5 -4.5 249 249" nightly
padded "-33 -33 306 306" mac-nightly

build_icons() {
  local name="$1" tile="$2" mac="$3" s
  local set="$TMP/$name.iconset"
  local -a images=()
  for s in 16 20 24 32 40 48 64 128 256; do
    render "$tile" "$s" "$TMP/$name-$s.png"
    images+=("$TMP/$name-$s.png")
  done
  cargo run -q --locked -p xtask --no-default-features -- ico "$TMP/$name.ico" "${images[@]}"
  render "$mac" 1024 "$TMP/$name-1024.png"
  if command -v iconutil >/dev/null; then
    mkdir "$set"
    for s in 16 32 128 256 512; do
      render "$mac" "$s" "$set/icon_${s}x${s}.png"
      render "$mac" "$((s * 2))" "$set/icon_${s}x${s}@2x.png"
    done
    iconutil -c icns -o "$TMP/$name.icns" "$set"
  fi
}

build_icons photocraft "$SVG" "$TMP/mac.svg"
build_icons photocraft-nightly "$TMP/nightly.svg" "$TMP/mac-nightly.svg"
render "$SVG" 512 "$TMP/photocraft-512.png"
for s in 16 24 32 48 64 128 256 512; do
  dest="$DIR/hicolor/${s}x${s}/apps"
  mkdir -p "$dest"
  cp "$TMP/photocraft-$s.png" "$dest/ai.storyteller.photocraft.png"
done
mkdir -p "$DIR/hicolor/scalable/apps"
cp "$SVG" "$DIR/hicolor/scalable/apps/ai.storyteller.photocraft.svg"
cp "$SVG" "$DIR/photocraft-small.svg"
cp "$TMP"/*.ico "$TMP"/*-1024.png "$DIR/"
cp "$TMP/photocraft-nightly-256.png" "$DIR/photocraft-nightly.png"
if command -v iconutil >/dev/null; then
  cp "$TMP"/*.icns "$DIR/"
  cd "$DIR"
  python3 - <<'PY'
import hashlib
import json
from pathlib import Path

def sha(name):
    return hashlib.sha256(Path(name).read_bytes()).hexdigest()

names = ["photocraft-nightly" + ext for ext in (".png", "-1024.png", ".ico", ".icns")]
manifest = {
    "title": "tokapen nightly icons",
    "source": "photocraft.svg",
    "sha256": sha("photocraft.svg"),
    "method": "Render the 226-unit tile on a 249-unit canvas, or 306 units on macOS.",
    "outputs": {name: sha(name) for name in names},
}
Path("nightly-provenance.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
PY
else
  echo "iconutil unavailable: regenerate on macOS before committing the icons and manifest" >&2
  exit 1
fi
