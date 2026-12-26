#!/usr/bin/env bash
# (0.16.26) This release's files, each by itself, for the updates that bring only what changed (crates/parts):
#   scripts/make-parts.sh <site> <release folder> [<release folder> ...]
# <site>: the website's folder being made (make-release.sh), with this release's setup and home folder
# archive in it. Each <release folder>: an earlier release as it went up (its upload/pyr/ has both), newest
# first; the last five are plenty (whoever's further behind brings the whole).
# Writes <site>/parts/<version>/windows and .../linux: list.json, which latest2.json signs, and the pieces it
# names. Every patch is applied here, by Pyr's own code, before it's kept. Some minutes, and a few GB of memory.
set -euo pipefail
cd "$(dirname "$0")/.."
SITE=$1
shift
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
WORK=$(mktemp -d "${TMPDIR:-/var/tmp}/pyr-parts.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
# A setup's files as it puts them in Pyr's folder (without its own tools).
unpack() { # <release's site folder> <version> <into>
  mkdir -p "$3/windows" "$3/linux"
  7z x -y -o"$3/windows" "$1/Pyr-Setup-$2.exe" > /dev/null
  # (Nor the test bot: the setup only puts it in when it's asked to by hand, so an update leaves it be.)
  rm -rf "$3/windows/\$PLUGINSDIR" "$3/windows/pyr-bot.exe"
  tar -C "$3/linux" -xzf "$1/pyr-$2-linux-x86_64.tar.gz"
  for f in "windows/pyr.exe" "windows/pyr-mcp.exe" "windows/Uninstall Pyr.exe" linux/pyr linux/pyr-home.json; do
    [ -s "$3/$f" ] || { echo "$1: no $f in it" >&2; exit 1; }
  done
}
unpack "$SITE" "$VERSION" "$WORK/new"
# (The uninstaller as the setup writes it, not as 7-Zip works it out.)
cp "dist/windows/Uninstall Pyr.exe" "$WORK/new/windows/Uninstall Pyr.exe"
WIN=() LIN=()
for R in "$@"; do
  S=$R
  [ -d "$R/upload/pyr" ] && S=$R/upload/pyr
  V=$(basename "$(ls "$S"/Pyr-Setup-[0-9]*.exe | head -n 1)" .exe)
  V=${V#Pyr-Setup-}
  [ "$V" = "$VERSION" ] && { echo "$R is this very version" >&2; exit 1; }
  unpack "$S" "$V" "$WORK/$V"
  WIN+=(--old "$WORK/$V/windows")
  LIN+=(--old "$WORK/$V/linux")
done
cargo build -q --release -p pyr-parts --features make --example parts
T=${CARGO_TARGET_DIR:-target}/release/examples/parts
rm -rf "$SITE/parts" && mkdir -p "$SITE/parts/$VERSION"
# (Both systems' at once, 0.16.30: one after the other it was the longest part of a release.)
"$T" --version "$VERSION" --new "$WORK/new/windows" "${WIN[@]}" --url "https://pyr.gg/parts/$VERSION/windows" --out "$SITE/parts/$VERSION/windows" \
  --optional pyr-server.exe --setup icons/ &
W=$!
"$T" --version "$VERSION" --new "$WORK/new/linux" "${LIN[@]}" --url "https://pyr.gg/parts/$VERSION/linux" --out "$SITE/parts/$VERSION/linux" &
L=$!
wait $W
wait $L
du -sh "$SITE/parts/$VERSION/windows" "$SITE/parts/$VERSION/linux"
