#!/bin/sh
# Every check before a push. Runs locally; there is no CI on GitHub.
set -eu
cd "$(dirname "$0")/.."
(cd web && bun install --frozen-lockfile && bun run check && bun test && bun run build)
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
sh -n install/agent.sh && sh -n install/hub.sh
docker run --rm -v "$PWD/install:/mnt:ro" koalaman/shellcheck:stable agent.sh hub.sh
echo "all checks passed"
