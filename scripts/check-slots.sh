#!/usr/bin/env bash
# The slots, played in the program itself as it's released: a server, a Pyr and the slots' downloads of their own, on a
# display nobody sees (Xvfb). Every slot is opened from the casino's Games menu, its art has to come (each pack asked
# for once), its page has to be there, and a press of Spin has to turn it.
#
#   scripts/check-slots.sh [pyr] [pyr-server] [the packs' folder]
#                                     (target/release's and dist/slot-packs/linux, unless they're given)
#   PICTURES=<folder>: each page as it was seen, and all of them on one sheet
#
# (A released Pyr has its slots' art not in itself but fetches it, which no test in the source sees. Needs Xvfb,
# xdotool, ImageMagick and python3.)
set -uo pipefail
APP=${1:-target/release/pyr}; SERVER=${2:-target/release/pyr-server}; PACKS=${3:-dist/slot-packs/linux}
[ -x "$APP" ] && [ -x "$SERVER" ] || { echo "no $APP or no $SERVER" >&2; exit 2; }
ls "$PACKS"/*.pack > /dev/null 2>&1 || { echo "no packs in $PACKS" >&2; exit 2; }
APP=$(realpath "$APP"); SERVER=$(realpath "$SERVER"); PACKS=$(realpath "$PACKS")
# (Never on the desktop of whoever runs it.)
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export PYR_BUG_SERVER=off PYR_PROPS_FEED=off LIBGL_ALWAYS_SOFTWARE=1
E=$(mktemp -d /tmp/pyr-slots-XXXXXX); mkdir -p "$E/home" "$E/pyr"; PIDS=()
PICTURES=${PICTURES:-$E/pictures}; mkdir -p "$PICTURES"
end() {
  for p in "${PIDS[@]}"; do kill "$p" 2> /dev/null; done
  sleep 0.5
  for p in "${PIDS[@]}"; do kill -9 "$p" 2> /dev/null; done
  rm -rf "$E"
}
trap end EXIT
D=94; while [ -e "/tmp/.X$D-lock" ]; do D=$((D + 1)); done
setsid Xvfb ":$D" -screen 0 1640x1040x24 > "$E/x.log" 2>&1 < /dev/null & PIDS+=($!)
setsid python3 -I -m http.server 17847 --bind 127.0.0.1 --directory "$PACKS" > "$E/web.log" 2>&1 < /dev/null & PIDS+=($!); sleep 1.5
# (Somebody who has Pyr Casino from the Library.)
echo '{"display_name":"Blue","settings":{"poker_installed":true}}' > "$E/pyr/config.json"; printf 'pcm.!default {\n  type null\n}\n' > "$E/home/.asoundrc"
AT=(--data "$E/server" --bind 127.0.0.1:17796 --public-host 127.0.0.1 --directory off)
"$SERVER" "${AT[@]}" --name "Ember Hall" links > "$E/links.txt" 2> /dev/null
LINK=$(grep '^PYR_OWNER_LINK=' "$E/links.txt" | cut -d= -f2-)
setsid "$SERVER" "${AT[@]}" run > "$E/server.log" 2>&1 < /dev/null & PIDS+=($!); sleep 1.5
export DISPLAY=":$D"
HOME="$E/home" PYR_HOME="$E/pyr" PYR_SLOTS_URL=http://127.0.0.1:17847 setsid "$APP" --join "$LINK" > "$E/pyr.log" 2>&1 < /dev/null & ME=$!; PIDS+=($ME); sleep 8
W=$(xdotool search --onlyvisible --name Pyr | head -1)
[ -n "$W" ] || { echo "Pyr's window didn't open"; tail -5 "$E/pyr.log"; exit 1; }
xdotool windowsize "$W" 1600 1000 windowmove "$W" 0 0; sleep 1
xdotool windowfocus "$W"
at() { xdotool mousemove "$1" "$2"; sleep 0.25; xdotool mousedown 1; sleep 0.12; xdotool mouseup 1; sleep "${3:-0.6}"; }
shot() { import -window root -crop 1600x1000+0+0 +repage "$1"; }
# The scene alone (no list of channels, no bar): how many of its pixels two pictures differ in, and how much there is in one.
SCENE=1380x780+214+64
far() { compare -metric AE -fuzz 8% <(convert "$1" -crop $SCENE +repage png:-) <(convert "$2" -crop $SCENE +repage png:-) null: 2>&1 | grep -oE '^[0-9.e+]+' | awk '{printf "%d", $1}'; }
full() { convert "$1" -crop $SCENE +repage -colorspace Gray -format '%[fx:int(1000*standard_deviation)]' info:; }
# Join, on the invitation; then the casino.
at 631 569 2.5; at 150 97 4
BAD=0
bad() { echo "BAD  $*"; BAD=1; }
slot() { # <its name> <its place in the Games menu>
  local n=$1 x=$2 y=$3 i=0 o f was=${LAST:-}
  # (Back to the lobby, where the Games button is; in the lobby itself there's nothing there.)
  at 373 52 1.2; at 624 53 1; at "$x" "$y" 0.3; xdotool mousemove 200 506
  while ! grep -q "GET /$n-[0-9a-f]*\.pack.* 200 " "$E/web.log"; do
    i=$((i + 1)); [ $i -gt 60 ] && { shot "$PICTURES/$n.png"; bad "$n: its pack was never asked for"; return; }
    sleep 0.5
  done
  # (There when two looks half a second apart have as much in them.)
  sleep 4; shot "$PICTURES/$n.png"; f=$(full "$PICTURES/$n.png")
  at 1515 930 1.4; shot "$E/spun.png"; o=$(far "$PICTURES/$n.png" "$E/spun.png")
  LAST=$PICTURES/$n.png
  if [ "${f:-0}" -lt 100 ]; then bad "$n: an empty page ($f)"
  elif [ -n "$was" ] && d=$(far "$was" "$LAST") && [ "${d:-0}" -lt 500000 ]; then bad "$n: the page is still $(basename "$was" .png)'s ($d pixels other)"
  elif [ "${o:-0}" -lt 60000 ]; then cp "$E/spun.png" "$PICTURES/$n-spun.png"; bad "$n: Spin turns only $o pixels"
  else echo "ok   $n: its page is there ($f), Spin turns $o pixels"; fi
  sleep 4
}
# Memory of its own, in MB (on this display the graphics card's is among it).
mine() { awk '/^RssAnon/ {print int($2 / 1024)}' "/proc/$ME/status" 2> /dev/null; }
T0=$SECONDS; BEFORE=$(mine)
slot zeus 533 208;   slot candy 533 260;  slot mole 533 312;   slot fish 533 364;   slot ronin 533 416;  slot lives 533 468
slot frost 533 520;  slot light 533 572;  slot double 533 624; slot moon 753 208;   slot high 753 260;   slot grind 753 312
slot sticky 753 360; slot asgard 753 412; slot garden 753 464; slot ember 753 516;  slot bluff 753 568
for f in "$PACKS"/*.pack; do
  n=$(grep -c "GET /$(basename "$f") .* 200 " "$E/web.log")
  [ "$n" = 1 ] || bad "$(basename "$f") was asked for $n times"
done
grep -v " 200 " "$E/web.log" | grep -q '"GET ' && bad "a download went wrong: $(grep -v ' 200 ' "$E/web.log" | grep '"GET ' | head -1)"
kill -0 "$ME" 2> /dev/null || bad "Pyr has ended"
grep -E "ERROR|panick" "$E/pyr.log" "$E/server.log" | head -5 | grep . && bad "errors in the logs (above)"
# (A slot that's left keeps what it has for a minute, should its player come back.)
FULL=$(mine); at 373 52 1.2; xdotool mousemove 200 506; sleep 80; AFTER=$(mine)
echo "memory of its own: ${BEFORE:-?} MB in the lobby, ${FULL:-?} after the last slot, ${AFTER:-?} back in the lobby a minute and a half later ($((SECONDS - T0)) s in all)"
# (What it had for them is given back: see engine/src/rest.rs. Of 0.18.0's there were 1,055 MB more than before them, and with that mended about 60.)
[ "${AFTER:-9999}" -le $((${BEFORE:-0} + 300)) ] || bad "Pyr still has ${AFTER:-?} MB of its own, ${BEFORE:-?} before the slots"
montage "$PICTURES"/{zeus,candy,mole,fish,ronin,lives,frost,light,double,moon,high,grind,sticky,asgard,garden,ember,bluff}.png -tile 4x -geometry 640x400+4+4 "$PICTURES/sheet.jpg" 2> /dev/null
[ $BAD = 0 ] && echo "all good" || { mkdir -p /tmp/pyr-slots-pictures; cp "$PICTURES"/* /tmp/pyr-slots-pictures/ 2> /dev/null; echo "NOT all good (pictures in /tmp/pyr-slots-pictures)"; exit 1; }
