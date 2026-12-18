#!/bin/sh
# Proves that crates/age and the age CLI read each other's files: the CLI runs in an alpine container.
set -eu
cd "$(dirname "$0")/.."
cargo test -q --locked -p temuku-age --test interop -- --ignored --nocapture
