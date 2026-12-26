#!/usr/bin/env bash
# What Firelit Games made in Pyr's Studio (apps/made), to be in the Library with a release (0.17.0 and later):
#   KEY=path/to/pyr-release-key-2.txt scripts/make-made.sh
# dist/keeper/add/made.json is a list with them alone, signed with the release key: the Keeper takes it in as the release goes up
# (setup-keeper.sh). Their files go beside the rest in dist/library/files (library.tar). The same version again changes nothing
# there: one that's changed needs a version of its own, and this stops if it hasn't one (PUBLISHED: the last release's upload folder).
set -euo pipefail
cd "$(dirname "$0")/.."
: "${KEY:?the release key file}"
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
python3 -I - apps/made dist/library/files "$W/list.json" <<'PY'
import json, os, shutil, sys
src, files, out = sys.argv[1:]
said = json.load(open(os.path.join(src, "listing.json"), encoding="utf-8"))
made = []
for d in sorted(os.listdir(src)):
    m = next((json.load(open(os.path.join(src, d, f), encoding="utf-8")) for f in ("app.json", "plugin.json") if os.path.exists(os.path.join(src, d, f))), None)
    if not m:
        continue
    assert said.get(d), f"{d}: nothing's said about it in listing.json"
    to = os.path.join(files, d, m["version"])
    shutil.rmtree(to, ignore_errors=True)
    shutil.copytree(os.path.join(src, d), to, ignore=shutil.ignore_patterns(".*"))
    made.append({"id": d, "dir": f'{d}/{m["version"]}', "description": said[d]})
json.dump({"plugins": [], "made": made}, open(out, "w", encoding="utf-8"), ensure_ascii=False)
print(len(made), "made in the Studio")
PY
mkdir -p dist/keeper/add
cargo run -q -p pyr-proto --example library -- sign --key "$KEY" --in "$W/list.json" --files dist/library/files --out dist/keeper/add/made.json
if [ -n "${PUBLISHED:-}" ] && [ -f "$PUBLISHED/keeper/add/made.json" ]; then
  python3 -I - "$PUBLISHED/keeper/add/made.json" dist/keeper/add/made.json <<'PY'
import json, sys
was, now = ({m["id"]: m for m in json.loads(json.load(open(p))["index"]).get("made", [])} for p in sys.argv[1:])
print({m: (e["manifest"]["version"], e["what"]) for m, e in now.items()})
same = [i for i, m in now.items() if i in was and was[i]["manifest"]["version"] == m["manifest"]["version"] and [(f["path"], f["sha256"]) for f in was[i]["files"]] != [(f["path"], f["sha256"]) for f in m["files"]]]
if same:
    sys.exit(f"changed since the last release, and still called the same version: {', '.join(same)}")
PY
fi
ls -la dist/keeper/add/made.json
