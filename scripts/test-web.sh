#!/usr/bin/env bash
# Runs the automated tests in the web version (issue 230): the tests that
# `cargo test` runs in src/, built for wasm32-unknown-unknown (the web build's
# target) and run by wasm-bindgen-test-runner. Fails when one of them fails
# there; the runner names the failing test.
#
#   scripts/test-web.sh
#
# Where the tests run: in a headless browser when a WebDriver is found
# (geckodriver for Firefox or chromedriver for Chrome, on PATH or named by the
# GECKODRIVER or CHROMEDRIVER variable); otherwise in Node.js, which runs the
# same wasm build in a JavaScript engine but is not a browser. The report says
# which one ran.
#
# Needs, once per machine: the wasm32 target and the wasm-bindgen CLI as for
# scripts/build/web.sh (the CLI installs wasm-bindgen-test-runner too), and
# Node.js or a WebDriver with its browser. The run uses no network: cargo runs
# offline, and the runner only talks to the browser on this machine.
#
# A test that cannot run in the web version is never skipped silently. A unit
# test carries `#[cfg_attr(target_arch = "wasm32", ignore = "reason")]` (any
# `ignore = "reason"` in src/ is listed); the
# tests in tests/ are not built for the web. Each one is listed with its reason
# at the end, and also in the summary of scripts/check (through $CHECK_NOTES).
set -euo pipefail

cd "$(dirname "$0")/.."

lock_version=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
cli_version=$(wasm-bindgen-test-runner --version | awk '{print $2}')
if [ "$lock_version" != "$cli_version" ]; then
    echo "wasm-bindgen-test-runner is $cli_version, Cargo.lock needs $lock_version:" >&2
    echo "  cargo install wasm-bindgen-cli --version $lock_version --locked" >&2
    exit 1
fi

if [ -n "${GECKODRIVER:-}" ] || [ -n "${CHROMEDRIVER:-}" ] \
    || command -v geckodriver >/dev/null || command -v chromedriver >/dev/null; then
    export WASM_BINDGEN_USE_BROWSER=1
    engine="a headless browser"
elif command -v node >/dev/null; then
    engine="Node.js (no WebDriver found, so not in a browser)"
else
    echo "Neither a WebDriver (geckodriver, chromedriver) nor Node.js was found." >&2
    exit 1
fi

# Every test that does not run in the web version, with its reason.
not_run=$(
    awk '
        /ignore = "/ {
            reason = $0
            sub(/.*ignore = "/, "", reason)
            sub(/".*/, "", reason)
            next
        }
        reason != "" && /fn [a-z0-9_]+\(/ {
            name = $0
            sub(/.*fn /, "", name)
            sub(/\(.*/, "", name)
            printf "%s::%s: %s\n", FILENAME, name, reason
            reason = ""
        }
    ' $(find src -name '*.rs' | sort)
    awk '
        /#\[test\]/ { test = 1; next }
        test && /fn [a-z0-9_]+\(/ {
            name = $0
            sub(/.*fn /, "", name)
            sub(/\(.*/, "", name)
            printf "%s::%s: tests/ is not built for the web version: its tests check the repository'"'"'s files on disk, which a web page cannot read\n", FILENAME, name
            test = 0
        }
    ' $(find tests -name '*.rs' | sort)
)

report="Web tests run in $engine."
if [ -n "$not_run" ]; then
    report+=$'\n'"Tests that do not run in the web version:"
    while IFS= read -r line; do
        report+=$'\n'"  $line"
    done <<<"$not_run"
fi
echo "$report"
if [ -n "${CHECK_NOTES:-}" ]; then
    echo "$report" >>"$CHECK_NOTES"
fi

echo "Running the tests in the web version in $engine."
# Without debug info: with it the test module of the engine and the game is
# well over a gigabyte, which the runner has to load into memory.
CARGO_PROFILE_DEV_DEBUG=false \
    CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
    cargo test --offline --target wasm32-unknown-unknown --lib --bins
