#!/usr/bin/env bash
# Compact mode, on the program itself: Pyr's window folds to the slim one and opens out again, each time to the size
# and the corner it had; Settings opens it out for as long as it's there; and it's as it was left when Pyr's started
# again. A server and a Pyr of their own, on a display nobody sees (Xvfb).
#
#   scripts/check-compact.sh [pyr] [pyr-server]          (target/release's, unless they're given)
#   PICTURES=<folder>: what it saw
#
# (Needs Xvfb, xdotool and ImageMagick.)
set -uo pipefail
APP=${1:-target/release/pyr}; SERVER=${2:-target/release/pyr-server}; PICTURES=${PICTURES:-/tmp/pyr-compact-pictures}
[ -x "$APP" ] && [ -x "$SERVER" ] || { echo "no $APP or no $SERVER" >&2; exit 2; }
APP=$(realpath "$APP"); SERVER=$(realpath "$SERVER")
# (Never on the desktop of whoever runs it.)
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export PYR_BUG_SERVER=off PYR_PROPS_FEED=off LIBGL_ALWAYS_SOFTWARE=1
E=$(mktemp -d /tmp/pyr-compact-XXXXXX); mkdir -p "$E/home" "$E/pyr" "$PICTURES"; PIDS=()
end() {
  for p in "${PIDS[@]}"; do kill "$p" 2> /dev/null; done
  sleep 0.5
  for p in "${PIDS[@]}"; do kill -9 "$p" 2> /dev/null; done
  rm -rf "$E"
}
trap end EXIT
D=93; while [ -e "/tmp/.X$D-lock" ]; do D=$((D + 1)); done
setsid Xvfb ":$D" -screen 0 1600x1000x24 > "$E/x.log" 2>&1 < /dev/null & PIDS+=($!); sleep 1.5
echo '{"display_name":"Blue"}' > "$E/pyr/config.json"; printf 'pcm.!default {\n  type null\n}\n' > "$E/home/.asoundrc"
AT=(--data "$E/server" --bind 127.0.0.1:17798 --public-host 127.0.0.1 --directory off)
"$SERVER" "${AT[@]}" --name "Ember Hall" links > "$E/links.txt" 2> /dev/null
LINK=$(grep '^PYR_OWNER_LINK=' "$E/links.txt" | cut -d= -f2-)
setsid "$SERVER" "${AT[@]}" run > "$E/server.log" 2>&1 < /dev/null & PIDS+=($!); sleep 1.5
export DISPLAY=":$D"
start() {
  HOME="$E/home" PYR_HOME="$E/pyr" setsid "$APP" "$@" > "$E/pyr.log" 2>&1 < /dev/null & PYR=$!; PIDS+=("$PYR")
  W=""
  for _ in $(seq 40); do W=$(xdotool search --onlyvisible --name Pyr | head -1); [ -n "$W" ] && break; sleep 0.5; done
  [ -n "$W" ] || { echo "Pyr's window didn't open"; tail -5 "$E/pyr.log"; exit 1; }
  sleep 4
}
BAD=0
# Where the window is and how big: "WIDTHxHEIGHT RIGHT TOP" (its top right corner is what stays put).
where() { local X=0 Y=0 WIDTH=0 HEIGHT=0; eval "$(xdotool getwindowgeometry --shell "$W")"; echo "${WIDTH}x$HEIGHT $((X + WIDTH)) $Y"; }
is() { # <what> <size and corner it should have>
  local now; now=$(where); import -window root "$PICTURES/$(echo "$1" | tr -cs 'A-Za-z0-9' -).png"
  if [ "$now" = "$2" ]; then echo "ok   $1: $now"; else echo "BAD  $1: $now, not $2"; BAD=1; fi
}
# A click `$1` left of the window's right edge and `$2` down from its top.
click() { local w r t; read -r w r t <<< "$(where)"; xdotool mousemove $((r - $1)) $((t + $2)); sleep 0.25; xdotool click 1; sleep "${3:-1.6}"; }

start --join "$LINK"
xdotool windowmove "$W" 200 100; sleep 1
is "as it comes" "1280x800 1480 100"
# Join, on the invitation (0.17.1's welcome: its button's middle).
xdotool mousemove 840 584 click 1; sleep 2.5
click 22 12; is "folded" "340x660 1480 100"
# (More than a bare panel's on it: the server, its channels, my name.)
n=$(import -window "$W" - | convert - -format %k info:); [ "${n:-0}" -gt 300 ] && echo "ok   something's on it: $n colors" || { echo "BAD  nothing's on it: $n colors"; BAD=1; }
click 24 49; is "Settings opens it out" "1280x800 1480 100"
click 137 84; is "and it folds back after" "340x660 1480 100"
# (Moved: that's where it's from now on.)
xdotool windowmove "$W" 900 60; sleep 2.5
click 17 12; is "opened out, to where the full one was" "1280x800 1480 100"
click 22 12; is "folded again, to where the slim one was" "340x660 1240 60"
xdotool windowsize "$W" 300 380; sleep 2.5; is "at its least" "300x380 1200 60"
kill "$PYR"; sleep 2
grep -q '"compact": *true' "$E/pyr/config.json" && echo "ok   kept in the settings" || { echo "BAD  not kept in the settings"; BAD=1; }
start; is "started again, as it was left" "300x380 1200 60"
# (0.16.29: where the full one was is kept too.)
click 17 12; is "opened out, to where the full one was before that" "1280x800 1480 100"
click 22 12; is "and folded, to where the slim one was" "300x380 1200 60"
# Opened out from the screen's left edge, where there's no telling where the full one was: all of it on the screen.
xdotool windowmove "$W" 0 60; sleep 2.5
kill "$PYR"; sleep 2; rm -f "$E/pyr/window.json"
start; is "started again at the screen's left edge" "300x380 300 60"
click 17 12; is "opened out from there, and not off it" "1280x800 1280 60"
[ $BAD = 0 ] && echo "all good" || { echo "NOT all good (pictures in $PICTURES)"; exit 1; }
