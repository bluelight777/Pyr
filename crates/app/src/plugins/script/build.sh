#!/bin/bash
# script-runner.wasm.gz (crates/app/assets): the engine a plugin's script runs in, from QuickJS's source (the quickjs-ng project,
# MIT) and the three files here. It's built once and kept, as the app's other assets are; the same source and the same zig
# make the same file.
#   Q=<quickjs-ng's source> crates/app/src/plugins/script/build.sh       needs python3 with ziglang (pip install ziglang)
set -euo pipefail
H=$(cd "$(dirname "$0")" && pwd); W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; cd "$W"
python3 -I - "$H/prelude.js" > prelude.c <<'PY'
import sys
b = open(sys.argv[1], "rb").read()
print("const char prelude_js[] = {" + ",".join(map(str, b)) + ",0};\nconst unsigned prelude_js_len = %d;" % len(b))
PY
python3 -m ziglang cc -target wasm32-wasi -mexec-model=reactor -Oz -DNDEBUG -D_GNU_SOURCE -D_WASI_EMULATED_SIGNAL -D_WASI_EMULATED_PROCESS_CLOCKS \
  -DQUICKJS_NG_BUILD -I"$Q" -fno-sanitize=all -w -o runner.wasm "$H/runner.c" "$H/nothing.c" prelude.c "$Q/quickjs.c" "$Q/libregexp.c" "$Q/libunicode.c" "$Q/dtoa.c" \
  -Wl,--no-entry,-z,stack-size=1048576,--strip-all,--gc-sections -lwasi-emulated-signal -lwasi-emulated-process-clocks
gzip -9 -n -c runner.wasm > "$H/../../../assets/script-runner.wasm.gz"
ls -l "$H/../../../assets/script-runner.wasm.gz"; sha256sum "$H/../../../assets/script-runner.wasm.gz"
