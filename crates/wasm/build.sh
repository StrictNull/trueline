#!/bin/sh
# Builds the engine for the browser: crates/wasm/build.sh <folder>
# Writes engine.wasm, exporter.wasm, checker.wasm and engine.ts. Needs rustup, because Homebrew's Rust has no WebAssembly target.
set -eu
[ $# -eq 1 ] || { echo "usage: crates/wasm/build.sh <folder>" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$here/../.."

# Named here, because the first rustc on the path may be Homebrew's.
RUSTC=$(rustup which --toolchain 1.100.0 rustc)
export RUSTC
# Small files, and no unwinding: engine.ts starts a new engine if one ever stops.
export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_PANIC=abort

# Without this the files hold the paths of the sources, with the name of whoever builds them.
CARGO_ENCODED_RUSTFLAGS=$(printf -- '--remap-path-prefix=%s=/cargo\037--remap-path-prefix=%s=/trueline' "${CARGO_HOME:-$HOME/.cargo}" "$PWD")
export CARGO_ENCODED_RUSTFLAGS

build() { # <feature> <opt-level>
  # A folder for each, so that two runs side by side never pick up each other's file.
  target=target/wasm/$1
  CARGO_PROFILE_RELEASE_OPT_LEVEL=$2 rustup run 1.100.0 cargo build -q -p trueline-wasm --release \
    --target wasm32-unknown-unknown --target-dir "$target" --no-default-features --features "$1"
  cp "$target/wasm32-unknown-unknown/release/trueline_wasm.wasm" "$out/$1.wasm"
  echo "$1.wasm: $(wc -c <"$out/$1.wasm" | tr -d ' ') bytes, $(gzip -9 -c "$out/$1.wasm" | wc -c | tr -d ' ') gzipped"
}
build engine 3 # Runs while someone drags a slider, so fast comes before small.
build exporter z
build checker z
cp crates/wasm/engine.ts "$out/engine.ts"
