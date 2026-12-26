#!/usr/bin/env bash
# New words for games that are in the Library already, for a release to take along (0.17.1): KEY=path/to/pyr-release-key-2.txt scripts/make-words.sh
# installer/site/library/words.json says them; the list that's up now is fetched for the rest, and dist/keeper/add/words.json is for the Keeper to take in: it takes
# the words, and nothing else of it.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${KEY:?the release key file}"
mkdir -p dist/keeper/add
NOW=$(mktemp); trap 'rm -f "$NOW"' EXIT
curl -fsS "${LIVE:-https://pyr.gg/library/index4.json}" -o "$NOW"
cargo run -q -p pyr-proto --example library -- words --key "$KEY" --in "$NOW" --words installer/site/library/words.json --out dist/keeper/add/words.json
