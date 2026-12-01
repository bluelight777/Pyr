#!/usr/bin/env bash
# A Library-only update for pyr.gg (new versions of programs between releases, since the rebuild):
#   KEY=path/to/pyr-release-key-2.txt LIST=path/to/listing.json FILES=path/to/files \
#     scripts/make-library-upload.sh
# LIST is a program's listing (installer/site/library/*.json's form: {"plugins": [...]}, every
# file named, under FILES); it's signed with the release key, the program endorsed by it (as
# make-prop-bets.sh does for a release), and dist/library-upload/ is made: upload/library.tar
# (library/files/ with only the files it names), upload/keeper/add/<id>.json, upload/
# install-library.sh, and publish-library.cmd / publish-library.ps1 to put them on the VPS (the
# Keeper takes the listing in: install-library.sh).
# Or a skin (0.16.13, Static's, sent in and approved: listed between releases the same way): LIST
# is {"plugins": [], "skins": [one, as plugins.json lists it, with its "dir"]} and FILES left out: its folder in
# skins/<id>/ is what goes up, under its "dir". The Keeper takes skins in as it does add-ons.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${KEY:?the release key file}" "${LIST:?the listing}"
OUT=dist/library-upload
rm -rf "$OUT" && mkdir -p "$OUT/upload/keeper/add" "$OUT/stage/library/files"
ID=$(python3 -c '
import json, sys
d = json.load(open(sys.argv[1]))
p, s = d.get("plugins", []), d.get("skins", [])
assert len(p) + len(s) == 1, "one program or one skin a listing"
print(p[0]["id"] if p else s[0]["id"])' "$LIST")
if python3 -c 'import json, sys; sys.exit(0 if json.load(open(sys.argv[1])).get("skins") else 1)' "$LIST"; then
  # (a skin: its folder from skins/, under its "dir", as make-library.sh puts it)
  FILES=dist/skin-files
  rm -rf "$FILES" && mkdir -p "$FILES"
  python3 - "$LIST" "$FILES" <<'PY'
import json, os, shutil, sys
s = json.load(open(sys.argv[1]))["skins"][0]
src = os.path.join("skins", s["id"])
assert os.path.isdir(src), f"no {src}"
shutil.copytree(src, os.path.join(sys.argv[2], s["dir"]), ignore=shutil.ignore_patterns(".*"))
PY
fi
: "${FILES:?the files folder}"
cargo run -q -p pyr-proto --example library -- sign --endorse --key "$KEY" --in "$LIST" --files "$FILES" --out "$OUT/upload/keeper/add/$ID.json"
python3 - "$OUT/upload/keeper/add/$ID.json" "$FILES" "$OUT/stage/library" <<'PY'
import json, os, shutil, sys
signed, files, out = sys.argv[1], sys.argv[2], sys.argv[3]
index = json.loads(json.load(open(signed))["index"])
named = []
for p in index["plugins"]:
    named += [p.get("icon"), p.get("wasm")] + p.get("windows", []) + p.get("linux", [])
for s in index.get("skins", []):
    named += s.get("files", []) + [s.get("preview")]
urls = sorted({f["url"] for f in named if f})
for url in urls:
    assert url.startswith("files/") and ".." not in url, url
    dst = os.path.join(out, url)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(os.path.join(files, url[len("files/"):]), dst)
    # (Programs for Linux run as they are.)
    if "/linux/" in url and url.endswith(".exe"):
        os.chmod(dst, 0o755)
print(f"{len(urls)} files")
PY
tar --owner=0 --group=0 --numeric-owner -cf "$OUT/upload/library.tar" -C "$OUT/stage" library/files
rm -rf "$OUT/stage"
cp installer/site/install-library.sh "$OUT/upload/"
cp installer/site/publish-library.ps1 installer/site/publish-library.cmd "$OUT/"
ls -la "$OUT" "$OUT/upload" "$OUT/upload/keeper/add"
