#!/usr/bin/env bash
# An invite link that opens Pyr brings its invitation up, whichever way Pyr's window gets drawn: on an ordinary
# display, and on one where the first way fails and the next one is taken (no GLX there and no EGL to be found, as a
# PC with no DirectX 12 card is on Windows).
#
#   scripts/check-invite.sh [pyr]      (target/release/pyr, unless it's given)
#   PICTURES=<folder>: both windows as they were seen
#
# (Nobody sees the displays, and the server it's an invitation to doesn't have to be there. Needs Xvfb, ImageMagick
# and a Vulkan driver, the processor's own will do.)
set -uo pipefail
APP=$(realpath "${1:-target/release/pyr}"); [ -x "$APP" ] || { echo "no $APP" >&2; exit 2; }
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export PYR_BUG_SERVER=off LIBGL_ALWAYS_SOFTWARE=1
E=$(mktemp -d /tmp/pyr-invite-XXXXXX); PIDS=(); PICTURES=${PICTURES:-$E/pictures}; mkdir -p "$PICTURES"
end() { for p in "${PIDS[@]}"; do kill "$p" 2> /dev/null; done; sleep 0.5; for p in "${PIDS[@]}"; do kill -9 "$p" 2> /dev/null; done; rm -rf "$E"; }
trap end EXIT
BAD=0
# <its name> <Xvfb's word on GLX> <where EGL's drivers are looked for>
try() {
  local n=$1 d=93 h="$E/$1" i=0 card; mkdir -p "$h/home" "$h/pyr"
  while [ -e "/tmp/.X$d-lock" ]; do d=$((d + 1)); done
  setsid Xvfb ":$d" -screen 0 1300x840x24 "$2" GLX > "$h/x.log" 2>&1 < /dev/null & local x=$!; PIDS+=("$x"); sleep 1.5
  echo '{"display_name":"Blue"}' > "$h/pyr/config.json"; printf 'pcm.!default {\n  type null\n}\n' > "$h/home/.asoundrc"
  local ways=(); [ -n "$3" ] && ways=("__EGL_VENDOR_LIBRARY_DIRS=$3" "__EGL_VENDOR_LIBRARY_FILENAMES=$3/none.json")
  HOME="$h/home" PYR_HOME="$h/pyr" DISPLAY=":$d" setsid env "${ways[@]}" "$APP" --join pyr://127.0.0.1:9/owner-aaaaaaaaaaaaaaaa/51pTpC5NqdUQ > "$h/said.log" 2>&1 < /dev/null & local me=$!; PIDS+=("$me")
  # (Its Join button is Pyr's orange, where the welcome page has a grey one.)
  while [ $i -lt 40 ]; do
    i=$((i + 1)); sleep 0.5; DISPLAY=":$d" import -window root "$PICTURES/$n.png" 2> /dev/null
    card=$(convert "$PICTURES/$n.png" -crop 1x1+715+480 +repage -format '%[fx:r > 0.9 && g > 0.35 && g < 0.6 && b < 0.35]' info: 2> /dev/null)
    [ "$card" = 1 ] && break
  done
  local failed; failed=$(cat "$h/pyr/pyr.log" "$h/said.log" 2> /dev/null | grep -c "couldn't be drawn with")
  if [ -n "$3" ] && [ "$failed" = 0 ]; then echo "BAD  $n: the first way of drawing it didn't fail, so this shows nothing"; BAD=1
  elif [ "$card" != 1 ]; then echo "BAD  $n: the invitation never came up"; BAD=1
  else echo "ok   $n: the invitation's there after $((i / 2)) s ($failed ways of drawing it failed first)"; fi
  kill "$me" "$x" 2> /dev/null
}
try "an ordinary display" +extension ""
try "where the first way fails" -extension "$E/none"
[ $BAD = 0 ] && echo "all good" || { mkdir -p /tmp/pyr-invite-pictures; cp "$PICTURES"/*.png /tmp/pyr-invite-pictures/ 2> /dev/null; echo "NOT all good (pictures in /tmp/pyr-invite-pictures)"; exit 1; }
