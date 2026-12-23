#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

bindgen="${WASM_BINDGEN:-wasm-bindgen}"
opt="${WASM_OPT:-wasm-opt}"
want="$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)"

command -v "$bindgen" >/dev/null || { echo "wasm-bindgen $want not found: cargo install wasm-bindgen-cli --version $want --locked" >&2; exit 1; }
command -v "$opt" >/dev/null || { echo "wasm-opt not found: install binaryen" >&2; exit 1; }
have="$("$bindgen" --version | awk '{ print $2 }')"
[ "$have" = "$want" ] || { echo "wasm-bindgen is $have, Cargo.lock needs $want" >&2; exit 1; }

cargo build --locked --profile web --target wasm32-unknown-unknown -p daub
"$bindgen" --target web --no-typescript --out-dir web/pkg --out-name daub "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/daub.wasm"
"$opt" -Oz --strip-debug --strip-producers -o web/pkg/daub_bg.wasm.opt web/pkg/daub_bg.wasm
mv web/pkg/daub_bg.wasm.opt web/pkg/daub_bg.wasm

raw="$(wc -c < web/pkg/daub_bg.wasm | tr -d ' ')"
gz="$(gzip -9 -c web/pkg/daub_bg.wasm | wc -c | tr -d ' ')"
echo "web/pkg/daub_bg.wasm: $raw bytes, $gz gzipped"
