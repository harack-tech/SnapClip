#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
manifest="$repo_root/spikes/phase0/gui-renderer/Cargo.toml"
binary="$repo_root/spikes/phase0/gui-renderer/target/release/phase0-gui-renderer"

export PATH="$HOME/.cargo/bin:$PATH"
cd "$repo_root"

for renderer in glow wgpu; do
    printf '=== renderer-%s ===\n' "$renderer"
    cargo build --manifest-path "$manifest" --release \
        --no-default-features --features "renderer-$renderer"
    stat -c 'binary_bytes=%s' "$binary"
    /usr/bin/time -v "$binary"
done
