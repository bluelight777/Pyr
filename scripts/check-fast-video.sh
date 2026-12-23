#!/usr/bin/env bash
# Whether a built Pyr has its fast video code: OpenH264's x86 assembly, which only goes in when NASM's
# there to make it (`apt install nasm`). Without it Pyr still works, three times slower at every
# picture it makes or plays: 0.16.19 to 0.16.22 went out so, after the builds moved to a PC without
# NASM (Dec 10 to 22, 2026). So the installers' scripts ask this, and make nothing of a program
# without it.
#
#   scripts/check-fast-video.sh <pyr or pyr.exe> ...
set -euo pipefail
for f in "$@"; do
  # (Three of the assembly's own tables of numbers: a shuffle of its transform's, the weights its
  # motion's in-between pixels are made with, and the signs its differences are summed with. None may
  # hold a \x0a: that's a line's end, and grep looks within a line.)
  for mark in '\x00\x80\x03\x80\x01\x80\x02\x80\x04\x80\x07\x80\x05\x80\x06\x80' \
              '\x01\xfb\x01\xfb\xfb\x01\xfb\x01\x01\xfb\x01\xfb\xfb\x01\xfb\x01' \
              '\x01\x01\x01\x01\x01\x01\x01\x01\x01\xff\x01\xff\x01\xff\x01\xff'; do
    LC_ALL=C grep -qaP "$mark" "$f" || {
      echo "$f was built without its fast video code: install NASM, take away the old build of" >&2
      echo "openh264-sys2 and mozjpeg-sys (target*/release/build/openh264-sys2*, .../mozjpeg-sys*) and build again" >&2
      exit 1
    }
  done
done
