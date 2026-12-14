#!/usr/bin/env bash
set -euo pipefail

prefix="${SNAPCLIP_FFMPEG_PREFIX:-$HOME/.local/snapclip-deps/ffmpeg-8.0.1}"
work_dir="${TMPDIR:-/tmp}/snapclip-phase0-bench"
input="${1:-$work_dir/720p-h264.mp4}"

if [ ! -x "$prefix/bin/ffmpeg" ]; then
    printf 'FFmpeg 8 executable not found: %s/bin/ffmpeg\n' "$prefix" >&2
    exit 2
fi

if [ "$#" -eq 0 ]; then
    if ! ffmpeg -hide_banner -encoders 2>&1 | grep 'libopenh264' >/dev/null; then
        printf 'System FFmpeg needs the libopenh264 encoder, or pass an H.264 fixture path.\n' >&2
        exit 2
    fi
    mkdir -p "$work_dir"
    ffmpeg -hide_banner -loglevel error \
        -f lavfi -i 'testsrc2=size=1280x720:rate=30' \
        -t 20 -an -c:v libopenh264 -profile:v constrained_baseline \
        -b:v 3M -g 60 -threads 1 -y "$input"
fi

if [ ! -f "$input" ]; then
    printf 'H.264 fixture not found: %s\n' "$input" >&2
    exit 2
fi

printf '%s\n' '=== host ==='
cat /etc/os-release
lscpu | grep -E 'Architecture|CPU\\(s\\)|Model name'
free -h
if command -v glxinfo >/dev/null 2>&1; then
    glxinfo -B || printf '%s\n' 'GPU_QUERY_FAILED'
else
    printf '%s\n' 'GPU_QUERY_NOT_AVAILABLE'
fi

export LD_LIBRARY_PATH="$prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
printf '%s\n' '=== decoder ==='
"$prefix/bin/ffmpeg" -version | head -n 2
"$prefix/bin/ffprobe" -v error -select_streams v:0 \
    -show_entries stream=codec_name,profile,width,height,r_frame_rate,nb_frames,duration \
    -of default=noprint_wrappers=1 "$input"
printf 'fixture_bytes='
stat -c '%s' "$input"

for run in 1 2 3; do
    printf '=== single-thread software decode run %s ===\n' "$run"
    /usr/bin/time -v "$prefix/bin/ffmpeg" \
        -hide_banner -benchmark -nostats -loglevel info -threads 1 \
        -i "$input" -an -f null -
done
