#!/bin/sh
# Builds every app in this folder into an .sse file for the shell. Needs Rust with the wasm32-unknown-unknown target.
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown ${SSE_CARGO}
cd ..
for a in calculator isender settings; do
    cargo run -q --bin preview -- --sse-pack kit/$a/app.json kit/target/wasm32-unknown-unknown/release/$a.wasm assets/apps/$a.sse
done
cargo run -q --bin preview -- --sse-pack kit/gallery/app.json kit/target/wasm32-unknown-unknown/release/gallery.wasm kit/gallery/gallery.sse
