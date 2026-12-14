#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 1 ]; then
    printf 'Usage: %s <trusted-linux-binary>\n' "$0" >&2
    exit 2
fi

binary="$1"
if [ ! -x "$binary" ]; then
    printf 'Executable binary not found: %s\n' "$binary" >&2
    exit 2
fi
if ! command -v ldd >/dev/null; then
    printf '%s\n' 'ldd is required for Linux shared-library diagnostics.' >&2
    exit 2
fi

dependencies="$(ldd "$binary")" || {
    printf 'Unable to inspect linked libraries for %s\n' "$binary" >&2
    exit 1
}
printf '%s\n' "$dependencies"

if grep -q 'not found' <<<"$dependencies"; then
    printf '%s\n' 'One or more runtime shared libraries are missing.' >&2
    exit 1
fi

if ! grep -Eq 'libav(format|codec|util)\.so' <<<"$dependencies"; then
    printf '%s\n' 'No linked FFmpeg runtime libraries were found in this binary.' >&2
    exit 1
fi
