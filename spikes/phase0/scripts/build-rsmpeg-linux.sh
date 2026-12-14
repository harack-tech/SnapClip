#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
prefix="${SNAPCLIP_FFMPEG_PREFIX:-$HOME/.local/snapclip-deps/ffmpeg-8.0.1}"

export PATH="$HOME/.cargo/bin:$PATH"
export LIBCLANG_PATH="${LIBCLANG_PATH:-/usr/lib64/llvm20/lib64}"
export BINDGEN_EXTRA_CLANG_ARGS="${BINDGEN_EXTRA_CLANG_ARGS:--isystem /usr/lib/clang/20/include}"
export FFMPEG_PKG_CONFIG_PATH="${FFMPEG_PKG_CONFIG_PATH:-$prefix/lib/pkgconfig}"
export LD_LIBRARY_PATH="$prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

if [ ! -f /usr/lib/clang/20/include/stddef.h ]; then
    printf '%s\n' 'Clang 20 resource stddef.h was not found.' >&2
    exit 2
fi

if [ ! -d "$LIBCLANG_PATH" ] || [ ! -d "$FFMPEG_PKG_CONFIG_PATH" ]; then
    printf 'Missing libclang or FFmpeg pkg-config directory: %s %s\n' \
        "$LIBCLANG_PATH" "$FFMPEG_PKG_CONFIG_PATH" >&2
    exit 2
fi

cd "$repo_root/spikes/phase0/ffmpeg8-rsmpeg"
cargo run --release
