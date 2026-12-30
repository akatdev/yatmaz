#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
for tool in cargo rustup node npm; do
    if ! command -v "$tool" >/dev/null; then
        echo "$tool not found. Follow the setup steps in README.md." >&2
        exit 1
    fi
done
if ! rustup target list --installed | grep -qx wasm32-unknown-unknown; then
    rustup target add wasm32-unknown-unknown
fi
if ! node -e "process.exit(require('./node_modules/three/package.json').version === require('./package.json').dependencies.three ? 0 : 1)" 2>/dev/null; then
    npm ci --no-audit --no-fund --ignore-scripts
fi
cargo build -j2 -p yatmaz-wasm --release --locked --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/yatmaz_wasm.wasm web/yatmaz.wasm
mkdir -p web/vendor
cp node_modules/three/build/three.{core,module}.js web/vendor/
cp node_modules/three/examples/jsm/geometries/RoundedBoxGeometry.js web/vendor/
if [ "${1:-}" = "--build" ]; then exit 0; fi
exec node scripts/serve.mjs "$@"
