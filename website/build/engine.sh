#!/bin/sh
# Makes sure that the engine is there before the site is built. Git does not keep it, because it is built from
# the Rust code in this repository. Runs in website/, as the first part of "bun run build".
set -eu
dir=src/lib/engine
[ -f $dir/engine.ts ] && [ -f $dir/engine.wasm ] && [ -f $dir/exporter.wasm ] && [ -f $dir/checker.wasm ] && exit 0

rust=1.100.0 # The same version as in crates/wasm/build.sh.
if ! command -v rustup >/dev/null; then
  # A build server gets Rust by itself. On someone's own computer, that is their choice.
  if [ -z "${CI:-}${WORKERS_CI:-}" ]; then
    echo "The engine is not built yet, and that needs rustup. Install it from https://rustup.rs and run this again." >&2
    exit 1
  fi
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain none --no-modify-path
  PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
  export PATH
fi
rustup -q toolchain install $rust --profile minimal --target wasm32-unknown-unknown --no-self-update
../crates/wasm/build.sh $dir
