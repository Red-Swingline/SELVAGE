#!/bin/sh
# Builds selvage.nro. Needs Rust and Docker; no devkitPro install required.
set -e
cd "$(dirname "$0")"
rustup target add aarch64-unknown-none >/dev/null 2>&1
cargo build --release -p game-ffi --target aarch64-unknown-none
docker run --rm -u "$(id -u):$(id -g)" -v "$PWD:/work" -w /work/switch \
    devkitpro/devkita64:latest bash -lc 'export PATH=$DEVKITPRO/tools/bin:$PATH; make'
ls -l selvage.nro
