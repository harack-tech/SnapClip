# Phase 3 probe fixtures

Run `bash crates/snapclip-ffmpeg/tests/fixtures/generate.sh [output-dir]` from
the repository root. The default destination is `target/phase3-fixtures/`.
Generated media and the probe manifest stay under `target/`; only this
reproducible generator is tracked.

The script requires `ffmpeg`, `ffprobe`, `python3`, and the `libopenh264`,
`aac`, `mpeg4`, `mjpeg`, `libmp3lame`, and `pcm_s16le` encoders. Override
executables with `SNAPCLIP_FIXTURE_FFMPEG` and `SNAPCLIP_FIXTURE_FFPROBE`.
Missing tools or encoders fail the script explicitly; fixtures are never
silently skipped.

The generated manifest records the generator version/configuration and
ffprobe's format/stream metadata for each media file. It includes valid
empty-stream and unsupported-codec Matroska inputs as separate edge cases,
in addition to the eleven required fixture categories. Phase 4 also adds a
1920x1080 video for preview downscaling, a 44.1 kHz stereo WAV for audio
resampling, and a 5.1 WAV for channel downmix tests.
