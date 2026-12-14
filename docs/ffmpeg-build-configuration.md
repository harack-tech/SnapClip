# Phase 3 FFmpeg build configuration

## Product Probe library

The Phase 3 product dependency is confined to `crates/snapclip-ffmpeg`:
`rsmpeg = "=0.18.0+ffmpeg.8.0"` (resolved crate `rsmpeg 0.18.0+ffmpeg.8.0`,
with build-time `rusty_ffmpeg 0.16.7+ffmpeg.8`). Linux builds use Rust/Cargo
1.100.1, Clang/libclang 20, and FFmpeg 8.0.1 shared libraries. The rsmpeg
binding-generation commands use:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
export LIBCLANG_PATH=/usr/lib64/llvm20/lib64
export BINDGEN_EXTRA_CLANG_ARGS='-isystem /usr/lib/clang/20/include'
export FFMPEG_PKG_CONFIG_PATH="$HOME/.local/snapclip-deps/ffmpeg-8.0.1/lib/pkgconfig"
export PKG_CONFIG_PATH="$HOME/.local/snapclip-deps/ffmpeg-8.0.1/lib/pkgconfig"
export LD_LIBRARY_PATH="$HOME/.local/snapclip-deps/ffmpeg-8.0.1/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
```

The measured FFmpeg library versions are `libavformat 62.3.100`,
`libavcodec 62.11.100`, `libavutil 60.8.100`, `libswscale 9.1.100`, and
`libswresample 6.1.100`. The tested source build enabled shared libraries and
disabled static libraries, GPL, nonfree components, autodetection, docs, and
debug support. Its FFmpeg license reports LGPL 2.1 or later. These settings
describe the tested private FFmpeg prefix; they are not a complete release
redistribution or legal sign-off.

The binding headers and loaded library major versions are compared at runtime.
The library reports FFmpeg version, linked library versions, configuration
strings, and library licenses. A missing shared object can prevent the process
from starting before Rust code runs, so that loader failure cannot be reported
by the in-process API. For a trusted Linux binary, use:

```sh
bash crates/snapclip-ffmpeg/scripts/check-linked-libraries.sh <trusted-binary>
```

The script reports `ldd` resolution and fails when dependencies are missing.
Do not run `ldd` on an untrusted executable. Platform-private loader behavior
for Windows and macOS remains **NOT TESTED**; the Fedora-built binary's
glibc-2.28 compatibility also remains **NOT TESTED**.

## Test-fixture generator CLI

The fixture generator uses a separate system `ffmpeg` / `ffprobe` CLI and
requires the `libopenh264`, `aac`, `mpeg4`, `mjpeg`, `libmp3lame`, and
`pcm_s16le` encoders. On the recorded development host this is system FFmpeg
9.0.3, which is GPL-enabled; it is used only to create test inputs and is not
the product Probe library and is not copied into the product bundle. The
private FFmpeg 8 libraries and the system CLI are deliberately not mixed.

Before generation, `tests/fixtures/generate.sh` verifies the executables and
all required encoders, validates VFR timestamp variation and display-matrix
side data, and emits a manifest containing generator build information and
ffprobe metadata. Fixtures are generated under ignored
`target/phase3-fixtures/`; the binary media is not committed.

## Known rsmpeg zero-stream boundary

With the pinned `rsmpeg 0.18.0+ffmpeg.8.0`, `AVFormatContextInput::streams()`
calls `slice::from_raw_parts` even when FFmpeg reports `nb_streams == 0`. A
valid empty Matroska input yields a null stream-table pointer and zero length;
Rust's runtime precondition check aborted the integration-test process at
`rsmpeg/src/avformat/avformat.rs:226`. `snapclip-ffmpeg` checks the FFmpeg-owned
context's stream count and pointer table before calling `streams()`, rejects
zero streams as `NoStreams`, and rejects null, misaligned, oversized, or
incomplete stream tables as `InvalidStreamTable`. This is a local workaround;
the pinned dependency was not patched, forked, or changed.

The local FFmpeg Probe test suite exercises malformed MP4, a truncated MP4, a
valid empty Matroska, and a Matroska stream whose codec ID is unknown. The
observed result and exact test output are recorded in
[`reports/phase-3-report.md`](reports/phase-3-report.md).
