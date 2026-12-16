#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
output_dir="${1:-$repo_root/target/phase3-fixtures}"
ffmpeg_bin="${SNAPCLIP_FIXTURE_FFMPEG:-ffmpeg}"
ffprobe_bin="${SNAPCLIP_FIXTURE_FFPROBE:-ffprobe}"

command -v "$ffmpeg_bin" >/dev/null || {
    printf 'Required ffmpeg executable not found: %s\n' "$ffmpeg_bin" >&2
    exit 2
}
command -v "$ffprobe_bin" >/dev/null || {
    printf 'Required ffprobe executable not found: %s\n' "$ffprobe_bin" >&2
    exit 2
}
command -v python3 >/dev/null || {
    printf '%s\n' 'Required python3 executable not found.' >&2
    exit 2
}

h264_encoder=""
for candidate in libopenh264 libx264; do
    if "$ffmpeg_bin" -hide_banner -encoders 2>/dev/null |
        awk -v encoder="$candidate" '$2 == encoder { found = 1 } END { exit !found }'; then
        h264_encoder="$candidate"
        break
    fi
done
if [ -z "$h264_encoder" ]; then
    printf 'Required fixture encoder is unavailable: %s\n' 'libopenh264 or libx264' >&2
    exit 2
fi

for encoder in aac mpeg4 mjpeg libmp3lame pcm_s16le; do
    if ! "$ffmpeg_bin" -hide_banner -encoders 2>/dev/null |
        awk -v encoder="$encoder" '$2 == encoder { found = 1 } END { exit !found }'; then
        printf 'Required fixture encoder is unavailable: %s\n' "$encoder" >&2
        exit 2
    fi
done

mkdir -p "$output_dir"
output_dir="$(cd "$output_dir" && pwd)"

make_av_fixture() {
    local container="$1"
    local output="$2"
    shift 2
    "$ffmpeg_bin" -hide_banner -loglevel error -y \
        -f lavfi -i "testsrc2=size=160x90:rate=25" \
        -f lavfi -i "sine=frequency=440:sample_rate=48000" \
        -t 1 -map 0:v:0 -map 1:a:0 \
        -c:v "$h264_encoder" -b:v 200k -pix_fmt yuv420p \
        -c:a aac -b:a 64k "$@" -shortest -f "$container" "$output"
}

make_av_fixture mp4 "$output_dir/mp4-h264-aac.mp4" -movflags +faststart
make_av_fixture mov "$output_dir/mov-h264-aac.mov"
make_av_fixture matroska "$output_dir/mkv-h264-aac.mkv"

"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "testsrc2=size=160x90:rate=25" -t 1 \
    -an -c:v mpeg4 -q:v 5 -f avi "$output_dir/avi-mpeg4.avi"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "testsrc2=size=160x90:rate=25" -t 1 \
    -an -c:v mjpeg -q:v 4 -f avi "$output_dir/mjpeg.avi"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "sine=frequency=440:sample_rate=48000" -t 1 \
    -c:a libmp3lame -b:a 64k "$output_dir/audio-only.mp3"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "sine=frequency=440:sample_rate=48000" -t 1 \
    -c:a pcm_s16le "$output_dir/audio-only.wav"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "sine=frequency=440:sample_rate=44100" -t 1 \
    -ac 2 -c:a pcm_s16le "$output_dir/audio-44100-stereo.wav"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "anullsrc=sample_rate=48000:channel_layout=5.1" -t 1 \
    -c:a pcm_s16le "$output_dir/audio-5.1.wav"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "testsrc2=size=1920x1080:rate=25" -t 1 \
    -an -c:v "$h264_encoder" -b:v 1200k -pix_fmt yuv420p \
    -f matroska "$output_dir/high-resolution.mkv"

mkdir -p "$output_dir/vfr-source"
(
    cd "$output_dir/vfr-source"
    "$ffmpeg_bin" -hide_banner -loglevel error -y \
        -f lavfi -i "testsrc2=size=160x90:rate=1" -frames:v 4 frame-%02d.png
    cat > list.txt <<'EOF'
file 'frame-01.png'
duration 0.04
file 'frame-02.png'
duration 0.12
file 'frame-03.png'
duration 0.04
file 'frame-04.png'
duration 0.12
file 'frame-04.png'
EOF
    "$ffmpeg_bin" -hide_banner -loglevel error -y \
        -f concat -safe 0 -i list.txt -fps_mode passthrough \
        -c:v "$h264_encoder" -b:v 200k -pix_fmt yuv420p \
        -f matroska "$output_dir/vfr.mkv"
)
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "testsrc2=size=160x90:rate=25" -t 1 \
    -an -c:v "$h264_encoder" -b:v 200k -pix_fmt yuv420p \
    -f matroska "$output_dir/video-only.mkv"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -f lavfi -i "testsrc2=size=160x90:rate=25" \
    -f lavfi -i "sine=frequency=440:sample_rate=48000" \
    -f lavfi -i "sine=frequency=880:sample_rate=48000" \
    -t 1 -map 0:v:0 -map 1:a:0 -map 2:a:0 \
    -c:v "$h264_encoder" -b:v 200k -pix_fmt yuv420p \
    -c:a aac -b:a 64k -shortest -f matroska "$output_dir/multiple-audio.mkv"
"$ffmpeg_bin" -hide_banner -loglevel error -y \
    -display_rotation:v:0 90 -i "$output_dir/mp4-h264-aac.mp4" \
    -map 0 -c copy "$output_dir/rotation.mp4"
cp "$output_dir/mp4-h264-aac.mp4" "$output_dir/corrupted.mp4"
printf 'not a media stream\n' > "$output_dir/corrupted.mp4"
head -c 512 "$output_dir/mp4-h264-aac.mp4" > "$output_dir/truncated.mp4"

python3 - "$output_dir" <<'PY'
from pathlib import Path
import sys

directory = Path(sys.argv[1])
header = bytes.fromhex(
    "1A45DFA3 A3 "
    "4286 81 01 42F7 81 01 42F2 81 04 42F3 81 08 "
    "4282 88 6D6174726F736B61 4287 81 04 4285 81 02"
)
segment = bytes.fromhex(
    "18538067 01FFFFFFFFFFFFFF "
    "1549A966 9D 2AD7B1 83 0F4240 "
    "4D80 88 536E6170436C6970 5741 88 536E6170436C6970 "
    "1654AE6B 80 1F43B675 83 E7 81 00"
)
(directory / "no-streams.mkv").write_bytes(header + segment)

unsupported = (directory / "video-only.mkv").read_bytes()
known_codec_id = b"V_MPEG4/ISO/AVC"
replacement = b"V_UNKNOWN/XYZAB"
if len(known_codec_id) != len(replacement) or known_codec_id not in unsupported:
    raise SystemExit("Cannot create unsupported-codec fixture from this Matroska output")
(directory / "unsupported-codec.mkv").write_bytes(
    unsupported.replace(known_codec_id, replacement, 1)
)
PY

if ! "$ffprobe_bin" -v error -show_entries frame=best_effort_timestamp_time \
    -of default=noprint_wrappers=1:nokey=1 "$output_dir/vfr.mkv" |
    python3 -c '
import sys
values = [float(line.strip().rstrip(",")) for line in sys.stdin if line.strip().rstrip(",")]
intervals = [round(right-left, 6) for left, right in zip(values, values[1:])]
if len(set(intervals)) < 2:
    raise SystemExit("VFR fixture has no varying frame timestamp intervals")
'; then
    printf '%s\n' 'Generated VFR fixture did not retain variable PTS intervals.' >&2
    exit 2
fi

"$ffprobe_bin" -v error -show_entries stream_side_data=rotation,displaymatrix \
    -of json "$output_dir/rotation.mp4" > "$output_dir/rotation-side-data.json"
if ! grep -Eq '"rotation"|"displaymatrix"' "$output_dir/rotation-side-data.json"; then
    printf '%s\n' 'Generated rotation fixture has no display-matrix metadata.' >&2
    exit 2
fi

unsupported_codec="$("$ffprobe_bin" -v error -show_entries stream=codec_name \
    -of default=noprint_wrappers=1:nokey=1 "$output_dir/unsupported-codec.mkv")"
if [ "$unsupported_codec" != "unknown" ]; then
    printf '%s\n' 'Unsupported-codec fixture unexpectedly maps to a known codec.' >&2
    exit 2
fi

{
    printf 'generator=%s\n' "$("$ffmpeg_bin" -version | head -n 1)"
    "$ffmpeg_bin" -buildconf 2>&1 | sed 's/^/buildconf=/'
    printf '\n'
    : > "$output_dir/manifest-errors.txt"
    for fixture in \
        mp4-h264-aac.mp4 mov-h264-aac.mov mkv-h264-aac.mkv \
        avi-mpeg4.avi mjpeg.avi audio-only.mp3 audio-only.wav \
        audio-44100-stereo.wav audio-5.1.wav high-resolution.mkv vfr.mkv \
        video-only.mkv multiple-audio.mkv rotation.mp4 corrupted.mp4 \
        truncated.mp4 no-streams.mkv unsupported-codec.mkv
    do
        printf '## %s\n' "$fixture"
        if ! "$ffprobe_bin" -v error -show_format -show_streams -of json \
            "$output_dir/$fixture" 2>> "$output_dir/manifest-errors.txt"; then
            printf '{"probe_status":"error"}\n'
        fi
    done
} > "$output_dir/manifest.txt"

printf 'Generated Phase 3 fixtures in %s\n' "$output_dir"
