#!/usr/bin/env bash
# Builds garnish's web app into apps/desktop/web/dist/ (served as it is: `garnish serve --web <dist>`),
# as dsp-kitchen's apps/desktop/web/build.sh does:
#
#   index.html  kitchen's start page (kitchen-web `web/start/`, branded by app.json): it checks the
#               browser (hardware drawing, WebGPU, threads) while the app downloads, then starts it;
#               kitchen-transport.js (WebTransport for the page) and page.js (garnish's own page
#               scripts: picking a folder, files dropped on the page) load first
#   mt/         the app, threaded: GPUI's work and the rows' requests on web workers. Needs the page
#               cross-origin isolated (`garnish serve --web` sends the headers; elsewhere
#               isolate-sw.js adds them)
#   engine/     the engine (garnish-engine-web) for a page that runs alone (GitHub Pages): a
#               single-thread module in a worker of its own that reads the files the user picked
#               and answers the page's calls as `garnish serve` does; a served page does not use it
#   helper/     the helpers' module (garnish-table-helper): kitchen-web's helper workers read the
#               picked tables ahead of their opening, on the device's other cores
#
# Each .wasm and .js is also written compressed (.br for `garnish serve`, .gz for a plain host).
#
# Needs: the pinned nightly below with rust-src and the wasm32-unknown-unknown target (GPUI's web
# platform needs nightly, threads need -Z build-std), wasm-bindgen-cli of the version in Cargo.lock,
# wasm-opt (binaryen), brotli, gzip, python3, jq and clang (zarrs' C codecs for wasm32).
#
#   apps/desktop/web/build.sh            the app and the engine (GitHub Pages)
#   apps/desktop/web/build.sh mt         the app only (the container's: its server computes)
set -euo pipefail

export CC_wasm32_unknown_unknown="${CC_wasm32_unknown_unknown:-clang}"
export AR_wasm32_unknown_unknown="${AR_wasm32_unknown_unknown:-llvm-ar}"
command -v "$CC_wasm32_unknown_unknown" > /dev/null || { echo "clang not found (C codecs for wasm32)"; exit 1; }

# Pinned so a build can be repeated (dsp-kitchen's); update deliberately, with CI
TOOLCHAIN="${GARNISH_WEB_TOOLCHAIN:-nightly-2026-11-14}"
WHICH="${1:-all}"

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
dist="$here/dist"
target="${CARGO_TARGET_DIR:-$root/target}"

bindgen_version=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' "$root/Cargo.lock")
bindgen=$(command -v wasm-bindgen || true)
if [ -z "$bindgen" ] || ! "$bindgen" --version | grep -q " $bindgen_version\$"; then
    bindgen=$(ls ~/.cache/.wasm-pack/wasm-bindgen-*/wasm-bindgen 2>/dev/null | while read -r b; do "$b" --version | grep -q " $bindgen_version\$" && echo "$b" && break; done || true)
fi
[ -n "$bindgen" ] || { echo "wasm-bindgen $bindgen_version not found: cargo install wasm-bindgen-cli --version $bindgen_version"; exit 1; }
wasm_opt=$(command -v wasm-opt || ls -t ~/.cache/.wasm-pack/wasm-opt-*/bin/wasm-opt 2>/dev/null | head -1 || true)
[ -n "$wasm_opt" ] || { echo "wasm-opt not found (binaryen)"; exit 1; }
command -v brotli > /dev/null || { echo "brotli not found"; exit 1; }
command -v jq > /dev/null || { echo "jq not found"; exit 1; }
# kitchen's start page and page scripts, from the kitchen checkout Cargo uses
kitchen_web=$(cd "$root" && cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown | jq -r '.packages[] | select(.name == "kitchen-web") | .manifest_path')
web="$(dirname "$kitchen_web")/web"
[ -x "$web/start/stage.sh" ] || { echo "kitchen's start page not found at $web/start (kitchen >= 0.0.13)"; exit 1; }
rustup run "$TOOLCHAIN" rustc --version > /dev/null 2>&1 || rustup toolchain install "$TOOLCHAIN" --profile minimal --component rust-src --target wasm32-unknown-unknown

# $1: the folder under dist/; $2: the crate's library name; the rest: the cargo command
build() {
    local kind=$1 lib=$2 dir="$dist/$1" wasm
    shift 2
    echo "== $kind"
    (cd "$root" && "$@")
    wasm="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/$lib.wasm"
    rm -rf "$dir"
    "$bindgen" "$wasm" --out-dir "$dir" --target web
    "$wasm_opt" -O2 --enable-threads --enable-bulk-memory --enable-mutable-globals --enable-simd --enable-nontrapping-float-to-int --enable-sign-ext \
        "$dir/${lib}_bg.wasm" -o "$dir/${lib}_bg.wasm"
    du -h "$dir/${lib}_bg.wasm" | sed 's/^/   /'
}

mkdir -p "$dist"
rm -f "$dist"/page.js*
cp "$web/files.js" "$web/kitchen-transport.js" "$dist/"
# A page on its own says so; `garnish serve` answers this address with its name instead
echo '{"server": null}' > "$dist/garnish-serve.json"

if [ "$WHICH" = all ] || [ "$WHICH" = mt ]; then
    # Shared memory and atomics, a standard library built with them, and the exports
    # wasm-bindgen's thread support needs
    export CARGO_TARGET_DIR="$target/web-mt"
    RUSTFLAGS='-C target-feature=+atomics,+bulk-memory,+mutable-globals,+simd128' \
    build mt garnish_app_web rustup run "$TOOLCHAIN" cargo rustc -p garnish-app-web --lib --target wasm32-unknown-unknown --release \
        -Z build-std=std,panic_abort -- \
        -C link-arg=--shared-memory -C link-arg=--import-memory -C link-arg=--max-memory=4294967296 \
        -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base
fi
if [ "$WHICH" = all ] || [ "$WHICH" = engine ]; then
    # Single thread, in a worker of its own: the files the user picked stay on its one thread
    export CARGO_TARGET_DIR="$target/web-engine"
    RUSTFLAGS='-C target-feature=+simd128' \
    build engine garnish_engine_web rustup run "$TOOLCHAIN" cargo build -p garnish-engine-web --lib --target wasm32-unknown-unknown --release
    # The helpers' module (reads the picked tables ahead, on the device's other cores), one thread each
    RUSTFLAGS='-C target-feature=+simd128' \
    build helper garnish_table_helper rustup run "$TOOLCHAIN" cargo build -p garnish-table-helper --lib --target wasm32-unknown-unknown --release
    cp "$web/engine-worker.js" "$web/helpers.js" "$web/helper-worker.js" "$dist/engine/"
fi
# The start page, the compressed copies and app.json with the module's sizes
"$web/start/stage.sh" "$dist" "$here/app.json"
echo "Built into $dist (serve it: garnish serve --web $dist, or tools/isolated_server.py)"
