#!/usr/bin/env bash
# Assemble a release for pyr.gg from the built installers:
#   KEY=path/to/pyr-release-key.txt scripts/make-release.sh "What's new in this version"
# Output: dist/release/ with upload/pyr/ (the website folder, with a signed latest2.json: the
# release key since the rebuild signs it; latest.json stays as 0.13.28 left it, since the key
# that signed it was lost, and Pyrs that read it are told of the new one by the server),
# upload/install-site.sh and publish.cmd / publish.ps1 to put it on the VPS.
# (0.16.26) OLD_RELEASES="<release folder> ...", newest first: the earlier releases' folders (as this makes
# them) that Pyrs update from by what changed (scripts/make-parts.sh). Without it, everyone brings the whole.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NOTES=${1:-}
BASE=https://pyr.gg
OUT=dist/release
# Bug reports go to the server in release-env.sh: an installer without it built in (no Report
# a bug button, no error reports) isn't released.
. scripts/release-env.sh
BUGS=${PYR_BUG_SERVER%%/*}
# (0.14.0 shipped "SERVER2.24.121.231:7766": a word stuck to the address, so no report went.)
if ! printf '%s' "${BUGS%:*}" | grep -Eq '^([0-9]{1,3}\.){3}[0-9]{1,3}$|^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$'; then
  echo "The bug server's address in release-env.sh isn't an address (${BUGS%:*})." >&2
  exit 1
fi
for B in target-win/x86_64-pc-windows-gnu/release/pyr.exe target/release/pyr; do
  if [ -f "$B" ] && ! grep -qaF "$BUGS" "$B"; then
    echo "$B has no bug report server built in: build it with scripts/release-env.sh sourced." >&2
    exit 1
  fi
done
# The page's stylesheet must be whole: one stray "}" (0.9.0) made browsers drop the rule after
# it, and the top of the page piled up under the header.
python3 - installer/site/index.html <<'PY' || exit 1
import sys
s = open(sys.argv[1]).read()
css = s[s.index("<style>"):s.index("</style>")]
d = 0
for i, ch in enumerate(css):
    d += (ch == "{") - (ch == "}")
    if d < 0:
        sys.exit("index.html: a } with no { before it, line %d" % (s[:s.index("<style>") + i].count("\n") + 1))
if d:
    sys.exit("index.html: %d { never closed in the stylesheet" % d)
PY
rm -rf "$OUT" && mkdir -p "$OUT/upload/pyr"
SITE=$OUT/upload/pyr
# The page, with this release filled in (the page also reads latest2.json when it opens), and
# what it shows (pictures, fonts).
WIN_MB=$(( ($(stat -c %s "dist/Pyr-Setup-$VERSION.exe") + 500000) / 1000000 ))
TODAY=$(LC_ALL=C date +"%B %-d, %Y")
sed -e "s/{{VERSION}}/$VERSION/g" -e "s/{{WIN_MB}}/$WIN_MB/g" -e "s/{{DATE}}/$TODAY/g" installer/site/index.html > "$SITE/index.html"
cp installer/site/pyr-icon.png "$SITE/"
cp -r installer/site/assets "$SITE/"
# (0.16.14: hard links, not copies: the same bytes twice over took half a gigabyte of a tight disk.
# 0.16.26: once each; install-site.sh copies them, on the VPS, to the names that never change.)
cp -lf "dist/Pyr-Setup-$VERSION.exe" "$SITE/"
if [ -f "dist/pyr_${VERSION}_amd64.deb" ]; then
  cp -lf "dist/pyr_${VERSION}_amd64.deb" "$SITE/"
  DEB=(--deb "$SITE/pyr_${VERSION}_amd64.deb")
else
  echo "no .deb for $VERSION; the Linux download keeps the last one" >&2
  DEB=()
fi
# (0.16.7) Pyr for your home folder, on any Linux (installer/linux/build-tar.sh): Pyr's own
# updates there (signed as `linux`), and install.sh, which downloads it under the name that never
# changes and checks it against the checksum beside it (`curl -fsSL https://pyr.gg/install.sh | sh`).
TAR=dist/pyr-$VERSION-linux-x86_64.tar.gz
if [ -f "$TAR" ]; then
  cp -lf "$TAR" "$SITE/"
  echo "$(sha256sum < "$TAR" | cut -d' ' -f1)  pyr-linux-x86_64.tar.gz" > "$SITE/pyr-linux-x86_64.tar.gz.sha256"
  cp installer/site/install.sh "$SITE/install.sh"
  HOME_TAR=(--linux "$SITE/pyr-$VERSION-linux-x86_64.tar.gz")
else
  echo "no $TAR: Pyr in the home folder keeps the last one" >&2
  rm -f "$SITE/pyr-linux-x86_64.tar.gz.sha256"
  HOME_TAR=()
fi
# (0.16.26) The files by themselves, for the updates that bring only what changed.
PARTS=()
if [ -n "${OLD_RELEASES:-}" ]; then
  # (word by word: folders with no spaces in them)
  # shellcheck disable=SC2086
  scripts/make-parts.sh "$SITE" $OLD_RELEASES
  PARTS=(--windows-parts "$SITE/parts/$VERSION/windows/list.json" --linux-parts "$SITE/parts/$VERSION/linux/list.json")
else
  echo "no OLD_RELEASES: every Pyr brings the whole of $VERSION" >&2
fi
# (0.18) The slots' packs, one a machine, that Pyr fetches as it's first opened (crates/stage/build.rs makes them as the
# program's built: PYR_SLOT_PACKS=dist/slot-packs/<system>). Both systems' have to be the same, and what both programs ask
# for. What pyr.gg has already isn't uploaded again; nothing there is taken away, so older Pyrs keep finding theirs.
# (Beside the Library's files: no server can have "library" for its invite.)
if grep -qaF "$BASE/library/slots" target/release/pyr; then
  diff -r dist/slot-packs/linux dist/slot-packs/windows >&2 || { echo "the two systems' slot packs differ" >&2; exit 1; }
  mkdir -p "$SITE/library/slots"
  for F in dist/slot-packs/linux/*.pack; do
    SUM=$(sha256sum < "$F" | cut -c1-64)
    for B in target-win/x86_64-pc-windows-gnu/release/pyr.exe target/release/pyr; do
      grep -qaF "$SUM" "$B" || { echo "$B doesn't ask for $(basename "$F")" >&2; exit 1; }
    done
    LONG=$( (curl -sfI -m 60 "$BASE/library/slots/$(basename "$F")" || true) | tr -d '\r' | sed -n 's/^[Cc]ontent-[Ll]ength: *//p')
    [ "$LONG" = "$(stat -c %s "$F")" ] || cp -lf "$F" "$SITE/library/slots/"
  done
  echo "slot packs: $(ls dist/slot-packs/linux/*.pack | wc -l), of them new to pyr.gg: $(find "$SITE/library/slots" -name '*.pack' | wc -l)"
fi
# Every version released so far (apps show how many updates they're behind).
grep -qx "$VERSION" installer/site/releases.txt || echo "$VERSION" >> installer/site/releases.txt
RELEASED=$(paste -sd, installer/site/releases.txt)
cargo run -q -p pyr-proto --example release -- sign --key "$KEY" --version "$VERSION" --notes "$NOTES" --released "$RELEASED" \
  --base-url "$BASE" --windows "$SITE/Pyr-Setup-$VERSION.exe" "${DEB[@]}" "${HOME_TAR[@]}" "${PARTS[@]}" --out "$SITE/latest2.json"
# The Pyr Library (scripts/make-library.sh): its signed list and the apps' files, in one
# tar file (its folders are too deep to copy onto a PC one by one); install-site.sh puts them at
# /library/ on the website.
if [ -f dist/library/index.json ]; then
  # (index2.json: the list Pyr 0.8.1 and newer read; index.json: older Pyrs'.)
  tar --owner=0 --group=0 --numeric-owner -cf "$OUT/upload/library.tar" -C dist library/index.json $( [ -f dist/library/index2.json ] && echo library/index2.json ) library/files
elif [ -d dist/library/files ]; then
  # (Since the rebuild the Keeper keeps the lists: only files go up, for programs listed with
  # this release (keeper/add/, from make-prop-bets.sh).)
  tar --owner=0 --group=0 --numeric-owner -cf "$OUT/upload/library.tar" -C dist library/files
  echo "library.tar: the files only ($(cd dist/library/files && find . -type f | sed 's|^\./||' | paste -sd' '))"
else
  echo "no dist/library: the website keeps the library it has" >&2
fi
cp installer/site/install-site.sh "$OUT/upload/"
# The bug reports this release fixes (installer/site/fixed-bugs.txt, a number first on each
# line): install-site.sh marks them fixed on the VPS's guild server, where reports go.
if grep -Eq '^[0-9]+' installer/site/fixed-bugs.txt 2>/dev/null; then
  cp installer/site/fixed-bugs.txt "$OUT/upload/"
fi
mkdir -p "$OUT/upload/server" && cp dist/vps/pyr-server-linux-x86_64 dist/vps/pyr-server-linux-aarch64 "$OUT/upload/server/"
# Short links (https://pyr.gg/<code>): the invite directory, and the script that sets it up
# with pyr.gg's nginx settings the first time (install-site.sh runs it then; later releases
# just bring a new pyr-directory).
cp installer/site/setup-pyr-gg.sh "$OUT/upload/"
if [ -f dist/vps/pyr-directory-linux-x86_64 ]; then
  cp dist/vps/pyr-directory-linux-x86_64 "$OUT/upload/server/"
else
  echo "no dist/vps/pyr-directory-linux-x86_64: pyr.gg keeps the invite directory it has" >&2
fi
# The Pyr Library Keeper (dist/keeper, from scripts/make-keeper.sh): install-site.sh keeps it on
# the VPS, and sets it up again there once its Claude API key is in (setup-keeper.sh).
if [ -f dist/keeper/keeper-cert-2.json ]; then
  # (What we made in the Studio goes up with it: make-keeper.sh empties the folder that's in, so it's made after that.)
  [ -f dist/keeper/add/made.json ] || { echo "No dist/keeper/add/made.json: run scripts/make-made.sh, after make-keeper.sh." >&2; exit 1; }
  mkdir -p "$OUT/upload/keeper" && cp -r dist/keeper/. "$OUT/upload/keeper/"
  cp installer/site/setup-keeper.sh "$OUT/upload/"
else
  echo "no dist/keeper: the Library Keeper isn't in this release" >&2
fi
# The props feed's maker (dist/props, from scripts/make-props-feed.sh): install-site.sh sets it
# up on the VPS (setup-props.sh), where it makes https://pyr.gg/props/feed.json.
if [ -f dist/props/feed-cert.json ]; then
  mkdir -p "$OUT/upload/props" && cp -r dist/props/. "$OUT/upload/props/"
  cp installer/site/setup-props.sh "$OUT/upload/"
else
  echo "no dist/props: the props feed's maker isn't in this release" >&2
fi
cp installer/site/publish.ps1 installer/site/publish.cmd "$OUT/"
ls -la "$SITE"
