#!/bin/bash
# Tries installer/site/install-site.sh (what runs on the VPS when a release is published) without a VPS: a web
# folder of its own, and a pretend nginx, curl, systemctl and df before the real ones on the path. No service is
# there for it, so only what it does with the website's files runs. Touches nothing outside its own folder.
#   scripts/check-install-site.sh
set -euo pipefail
cd "$(dirname "$0")/.."
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
stop() { echo "check-install-site: $*" >&2; exit 1; }
mkdir -p "$W/bin"
export WEBROOT=$W/web PRETEND_FREE_KB=""
cat > "$W/bin/nginx" <<'X'
#!/bin/bash
[ "$1" = -T ] && printf 'server {\n  root %s;\n}\n' "$WEBROOT"
X
# The website, as itself: the file of the address's path.
cat > "$W/bin/curl" <<'X'
#!/bin/bash
for A in "$@"; do U=$A; done
P=${U#https://firelitgames.com/}
[ "$P" != "$U" ] && [ -f "$WEBROOT/$P" ] || exit 22
case " $* " in *" %{http_code} "*) printf 200 ;; *) cat "$WEBROOT/$P" ;; esac
X
printf '#!/bin/bash\nexit 0\n' > "$W/bin/systemctl"
# (df: the disk's own answer, or the room this try says there is, or words that make no sense.)
cat > "$W/bin/df" <<'X'
#!/bin/bash
[ -z "$PRETEND_FREE_KB" ] && exec /usr/bin/env -i PATH=/usr/bin:/bin df "$@"
[ "$PRETEND_FREE_KB" = odd ] && { echo "df: can't say"; exit 1; }
printf 'Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/vda1 52428800 1 %s 9%% /\n' "$PRETEND_FREE_KB"
X
chmod +x "$W/bin"/*

website() { # as it is before: two versions, their files by themselves, what the Keeper wrote
  rm -rf "$WEBROOT" && mkdir -p "$WEBROOT/pyr/parts/9.9.7" "$WEBROOT/pyr/parts/9.9.8" "$WEBROOT/pyr/library/files"
  ln -s pyr "$WEBROOT/ingle"
  local V
  for V in 9.9.7 9.9.8; do
    echo "setup $V" > "$WEBROOT/pyr/Pyr-Setup-$V.exe"
    echo "deb $V" > "$WEBROOT/pyr/pyr_${V}_amd64.deb"
    echo "tar $V" > "$WEBROOT/pyr/pyr-$V-linux-x86_64.tar.gz"
    echo "part $V" > "$WEBROOT/pyr/parts/$V/pyr.exe"
  done
  cp "$WEBROOT/pyr/Pyr-Setup-9.9.8.exe" "$WEBROOT/pyr/Pyr-Setup.exe"
  echo '{"manifest":"0.13.28"}' > "$WEBROOT/pyr/latest.json"
  echo '{"manifest":"9.9.8"}' > "$WEBROOT/pyr/latest2.json"
  echo '{"keeper":1}' > "$WEBROOT/pyr/library/index3.json"
}
upload() { # a release of 24 MB, as publish.ps1 leaves it on the VPS
  UP=$W/pyr-release-0123456789abcdef
  rm -rf "$UP" && mkdir -p "$UP/pyr/parts/9.9.9" "$UP/pyr/library/slots" "$W/l/library/files"
  head -c 24000000 /dev/zero > "$UP/pyr/Pyr-Setup-9.9.9.exe"
  echo "deb 9.9.9" > "$UP/pyr/pyr_9.9.9_amd64.deb"
  echo "tar 9.9.9" > "$UP/pyr/pyr-9.9.9-linux-x86_64.tar.gz"
  echo "part 9.9.9" > "$UP/pyr/parts/9.9.9/pyr.exe"
  echo "a slot" > "$UP/pyr/library/slots/zeus-1.pack"
  echo '{"manifest":"9.9.9"}' > "$UP/pyr/latest2.json"
  echo '{"manifest":"never"}' > "$UP/pyr/latest.json"
  echo "an app" > "$W/l/library/files/app.zip"
  echo '{"old":1}' > "$W/l/library/index.json"
  tar -cf "$UP/library.tar" -C "$W/l" library
  cp installer/site/install-site.sh "$UP/"
}
all() { (cd "$WEBROOT" && find . -type f -print0 | sort -z | xargs -0 sha256sum; find . -type l -printf '%p -> %l\n'); }
run() { PATH=$W/bin:$PATH bash "$UP/install-site.sh" > "$W/said.txt" 2>&1; }

# 1. With room: the release is there whole, under every name; what was there stays.
website; upload; PRETEND_FREE_KB=41943040
run || { cat "$W/said.txt"; stop "a release with room for it didn't go up"; }
P=$WEBROOT/pyr
for F in Pyr-Setup-9.9.9.exe Pyr-Setup.exe Ingle-Setup.exe; do [ "$(stat -c %s "$P/$F")" = 24000000 ] || stop "$F isn't the release's"; done
grep -q 9.9.9 "$P/pyr_amd64.deb" && grep -q 9.9.9 "$P/ingle_amd64.deb" && grep -q 9.9.9 "$P/pyr-linux-x86_64.tar.gz" || stop "a name that never changes has another version"
grep -q 9.9.9 "$P/latest2.json" || stop "latest2.json isn't the release's"
grep -q 0.13.28 "$P/latest.json" || stop "latest.json was written over"
[ "$(ls "$P/parts" | tr '\n' ' ')" = "9.9.8 9.9.9 " ] || stop "parts/ keeps $(ls "$P/parts" | tr '\n' ' ')"
[ -f "$P/library/slots/zeus-1.pack" ] && [ -f "$P/library/files/app.zip" ] && [ -f "$P/library/index3.json" ] || stop "the Library lost something"
[ -f "$P/Pyr-Setup-9.9.7.exe" ] || stop "an older setup is gone"
[ ! -e "$UP" ] || stop "the upload is still there"
grep -q "^Free on the VPS's disk: 40.0 GB$" "$W/said.txt" || { cat "$W/said.txt"; stop "it doesn't say how much is free"; }
# 2. A disk that's getting full: it goes up, and says for how many more.
website; upload; PRETEND_FREE_KB=614400
run || { cat "$W/said.txt"; stop "a release that just fits didn't go up"; }
grep -q "enough for about [0-9] more releases" "$W/said.txt" || { cat "$W/said.txt"; stop "it doesn't say for how many more there's room"; }
# 3. Without room: nothing is touched, and it says so.
website; upload; all > "$W/before.txt"; PRETEND_FREE_KB=512000
run && stop "it went up without room for it"
all | cmp -s - "$W/before.txt" || stop "without room, something was changed"
[ ! -e "$UP" ] || stop "without room, the upload stays on the disk"
grep -q "It wasn't published: the website and everything else here stay as they are." "$W/said.txt" || { cat "$W/said.txt"; stop "it doesn't say that nothing changed"; }
# 4. A df that can't say: as ever.
website; upload; PRETEND_FREE_KB=odd
run || { cat "$W/said.txt"; stop "it stops where df can't say"; }
grep -q 9.9.9 "$P/latest2.json" || stop "latest2.json isn't the release's (df can't say)"
# 5. The disk's own df.
website; upload; PRETEND_FREE_KB=""
run || { cat "$W/said.txt"; stop "it stops with this disk's own df"; }
grep -q "^Free on the VPS's disk: [0-9]" "$W/said.txt" || { cat "$W/said.txt"; stop "it can't read this disk's df"; }
echo "check-install-site: all five tries right"
