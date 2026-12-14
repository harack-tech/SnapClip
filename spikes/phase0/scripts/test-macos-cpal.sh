#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
cd "$repo_root"

expected_os_prefix="${1:-12}"
actual_os="$(sw_vers -productVersion)"
case "$actual_os" in
    "$expected_os_prefix".*) ;;
    *)
        printf 'Expected macOS %s.x; found macOS %s\n' "$expected_os_prefix" "$actual_os" >&2
        exit 2
        ;;
esac

rustc --version | grep -q '1.100.1' || {
    printf '%s\n' 'Rust 1.100.1 is required for this probe.' >&2
    exit 2
}

manifest='spikes/phase0/cpal-versions/Cargo.toml'
for feature in candidate-017 candidate-018; do
    printf '=== macOS %s; %s ===\n' "$actual_os" "$feature"
    cargo +1.100.1 run --release --manifest-path "$manifest" \
        --no-default-features --features "$feature"
done
