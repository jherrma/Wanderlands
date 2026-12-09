#!/usr/bin/env bash
# Builds the web version of Wanderlands into web/ (page) and web/pkg/ (generated).
#
# Needs, once per machine (on Linux, Windows or macOS):
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version 0.2.130 --locked
# The wasm-bindgen CLI version must equal the wasm-bindgen crate version in
# Cargo.lock; the script stops if they differ.
#
# Serve web/ with any static file server, for example:
#   python3 -m http.server --directory web 8080
# and open http://localhost:8080/ in a browser with WebGL2.
set -euo pipefail

cd "$(dirname "$0")/../.."

lock_version=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
cli_version=$(wasm-bindgen --version | awk '{print $2}')
if [ "$lock_version" != "$cli_version" ]; then
    echo "wasm-bindgen CLI is $cli_version, Cargo.lock needs $lock_version:" >&2
    echo "  cargo install wasm-bindgen-cli --version $lock_version --locked" >&2
    exit 1
fi

cargo build --profile wasm-release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir web/pkg \
    target/wasm32-unknown-unknown/wasm-release/wanderlands.wasm

echo "Web build ready in web/ (generated files in web/pkg/)."
