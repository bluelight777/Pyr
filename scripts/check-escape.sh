#!/usr/bin/env bash
# Escape closes what's open, clicked through on the program itself: a server and a Pyr of their own, on a display
# nobody sees (Xvfb), each thing opened, seen to be there, and Escape pressed: the window has to be as it was.
#
#   scripts/check-escape.sh [pyr] [pyr-server]          (target/release's, unless they're given)
#   PICTURES=<folder>: what it saw, where something's wrong
#
# (0.16.25 took Escape away from everything in Pyr but its films' full screen. Every test passed it, and it was
# caught by hand the day it was to go out. Needs Xvfb, xdotool and ImageMagick.)
set -uo pipefail
APP=${1:-target/release/pyr}; SERVER=${2:-target/release/pyr-server}; PICTURES=${PICTURES:-/tmp/pyr-escape-pictures}
[ -x "$APP" ] && [ -x "$SERVER" ] || { echo "no $APP or no $SERVER" >&2; exit 2; }
APP=$(realpath "$APP"); SERVER=$(realpath "$SERVER")
# (Never on the desktop of whoever runs it.)
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export PYR_BUG_SERVER=off PYR_PROPS_FEED=off LIBGL_ALWAYS_SOFTWARE=1
E=$(mktemp -d /tmp/pyr-escape-XXXXXX); mkdir -p "$E/home" "$E/pyr"; PIDS=()
end() {
  for p in "${PIDS[@]}"; do kill "$p" 2> /dev/null; done
  sleep 0.5
  for p in "${PIDS[@]}"; do kill -9 "$p" 2> /dev/null; done
  rm -rf "$E"
}
trap end EXIT
D=93; while [ -e "/tmp/.X$D-lock" ]; do D=$((D + 1)); done
setsid Xvfb ":$D" -screen 0 1440x940x24 > "$E/x.log" 2>&1 < /dev/null & PIDS+=($!); sleep 1.5
echo '{"display_name":"Blue"}' > "$E/pyr/config.json"; printf 'pcm.!default {\n  type null\n}\n' > "$E/home/.asoundrc"
AT=(--data "$E/server" --bind 127.0.0.1:17797 --public-host 127.0.0.1 --directory off)
"$SERVER" "${AT[@]}" --name "Ember Hall" links > "$E/links.txt" 2> /dev/null
LINK=$(grep '^PYR_OWNER_LINK=' "$E/links.txt" | cut -d= -f2-)
setsid "$SERVER" "${AT[@]}" run > "$E/server.log" 2>&1 < /dev/null & PIDS+=($!); sleep 1.5
export DISPLAY=":$D"
HOME="$E/home" PYR_HOME="$E/pyr" setsid "$APP" --join "$LINK" > "$E/pyr.log" 2>&1 < /dev/null & PIDS+=($!); sleep 7
W=$(xdotool search --onlyvisible --name Pyr | head -1)
[ -n "$W" ] || { echo "Pyr's window didn't open"; tail -5 "$E/pyr.log"; exit 1; }
xdotool windowsize "$W" 1400 900 windowmove "$W" 20 20; sleep 1
xdotool windowfocus "$W"
at() { xdotool mousemove "$1" "$2"; sleep 0.25; xdotool click "${3:-1}"; sleep 0.8; }
shot() { import -window root "$E/$1.png"; }
# How many pixels two of its pictures differ in.
far() { compare -metric AE -fuzz 6% "$E/$1.png" "$E/$2.png" null: 2>&1 | grep -oE '^[0-9.e+]+' | awk '{printf "%d", $1}'; }
# Join, on the invitation; then something to right-click.
at 550 540; sleep 2.5; at 800 881; xdotool type --delay 15 "hello there"; xdotool key Return; sleep 1.5
BAD=0
try() { # <what> <x y [button]> ...: the clicks that open it
  local what=$1 o a; shift
  xdotool mousemove 760 330; sleep 0.8; shot before
  # shellcheck disable=SC2086
  for c in "$@"; do at $c; done
  xdotool mousemove 760 330; sleep 0.5; shot open
  xdotool key Escape; sleep 0.9; xdotool mousemove 760 331; sleep 0.4; shot after
  o=$(far before open) a=$(far before after)
  if [ "${o:-0}" -gt 1500 ] && [ "${a:-9999}" -lt 700 ]; then
    echo "ok   $what: $o pixels of it, $a left after Escape"
  else
    echo "BAD  $what: $o pixels of it, $a left after Escape"; BAD=1; mkdir -p "$PICTURES"
    for p in before open after; do cp "$E/$p.png" "$PICTURES/$(echo "$what" | tr -cs 'A-Za-z0-9' -)$p.png"; done
  fi
}
try "the GIF picker" "1069 881"
try "the emoji picker" "1107 881"
try "the menu under the server's name" "158 68"
try "a message's menu" "470 810 3"
try "New channel" "303 68"
try "Settings" "308 892"
try "a profile card" "117 892"
try "a reply" "470 810 3" "510 691"
try "Forward to" "470 810 3" "518 723"
[ $BAD = 0 ] && echo "all good" || { echo "NOT all good (pictures in $PICTURES)"; exit 1; }
