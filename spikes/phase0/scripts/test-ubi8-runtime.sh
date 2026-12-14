#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 2 ]; then
    printf 'usage: bash %s <rsmpeg-binary> <ffmpeg-lib-directory>\n' "$0" >&2
    exit 2
fi

binary="$(realpath "$1")"
library_dir="$(realpath "$2")"
image="${SNAPCLIP_UBI8_IMAGE:-registry.access.redhat.com/ubi8/ubi:8.10}"

podman run --rm --pull=missing --security-opt label=disable \
    -v "$binary:/opt/app/phase0-ffmpeg8-rsmpeg:ro" \
    -v "$library_dir:/opt/ffmpeg/lib:ro" \
    -e LD_LIBRARY_PATH=/opt/ffmpeg/lib \
    "$image" /bin/bash -c '
        set -e
        getconf GNU_LIBC_VERSION
        rpm -q glibc
        exec /opt/app/phase0-ffmpeg8-rsmpeg
    '
