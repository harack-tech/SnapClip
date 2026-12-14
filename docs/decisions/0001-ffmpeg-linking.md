# ADR 0001: FFmpeg linking and runtime distribution

- Status: Phase 0 decision; Linux result is conditional on the tested toolchain.
- Scope: preview `libav*` API and the separate export CLI.

## Context

The candidate is `rsmpeg 0.18.0+ffmpeg.8.0` with `rusty_ffmpeg 0.16.7+ffmpeg.8` and FFmpeg 8.0.1. The source-built FFmpeg prefix is `$HOME/.local/snapclip-deps/ffmpeg-8.0.1`; its configure options include `--disable-gpl`, `--disable-nonfree`, `--enable-shared`, `--disable-static`, `--enable-pic`, and `--disable-autodetect`.

The successful Fedora 45 build used Rust 1.100.1, `LIBCLANG_PATH=/usr/lib64/llvm20/lib64`, `BINDGEN_EXTRA_CLANG_ARGS='-isystem /usr/lib/clang/20/include'`, and `FFMPEG_PKG_CONFIG_PATH=<prefix>/lib/pkgconfig`. The last variable is specific to `rusty_ffmpeg`; `PKG_CONFIG_PATH` alone does not select its linking mode.

With the earlier libclang 23 + bindgen 0.71.1 generation, `AVFormatContext` contained only `_address`, causing downstream field accesses to fail (18 Rust errors). Clang 20 regenerated fields; the rsmpeg release spike then compiled and printed `FFmpeg H.264 decoder: h264`. On that generated file, `AVCodecContext` had 16 fields, `AVFrame` 39, `AVPacket` 14, `AVStream` 18, `AVCodec` 11, `AVInputFormat` 7, `AVOutputFormat` 10, `SwsContext` 21, `AVFormatContext` 74, and `AVBitStreamFilter` 3. `SwrContext` is intentionally opaque in FFmpeg's public API (`_unused: [u8; 0]`), not the problematic `_address` fallback.

## Decision

1. Preview uses app-private, dynamically loaded FFmpeg 8 shared libraries. Do not bind rsmpeg 8 to arbitrary system FFmpeg libraries.
2. Keep preview API libraries separate from the external `ffmpeg` CLI used for export. Probe CLI version and required encoder before an export plan; missing CLI or required encoder must surface as an explicit error.
3. Use a platform-private loader path for the eventual product: Linux `$ORIGIN`-relative runtime path, Windows app-local DLL loading, and macOS `@loader_path`/`@rpath`. Only Linux `LD_LIBRARY_PATH` loading was exercised in Phase 0; production paths on all three OS families remain unimplemented and untested.
4. Linux distribution binaries and FFmpeg libraries must be built and runtime-tested in a RHEL 8-compatible environment with glibc 2.28 (UBI 8, AlmaLinux 8, Rocky Linux 8, or equivalent), not on the newer Fedora host.
5. Keep the FFmpeg LGPL-only build configuration. Do not bundle the host's GPL-enabled system FFmpeg package.

## Evidence and trade-offs

- `ldd` on the rsmpeg spike loaded private `libavcodec.so.62`, `libswresample.so.6`, and `libavutil.so.60`. FFmpeg 8.0.1 CLI and shared libraries ran on Fedora with `LD_LIBRARY_PATH=<prefix>/lib`.
- Fedora's system FFmpeg is 9.0.3; its SONAMEs include `libavcodec.so.63`, `libavformat.so.63`, and `libavutil.so.61`. The ABI differs from the private FFmpeg 8 set. The system CLI is a separate export candidate, not a preview-library substitute.
- The private prefix occupies 32,505,016 bytes; its `lib/` tree occupies 30,353,270 bytes. Fedora's listed FFmpeg 9 runtime/CLI packages occupy 24,623,796 installed bytes. These are not equivalent bundles: the private prefix includes pkg-config/development files and FFmpeg 8.0.1, while the OS-managed system packages are shared and supply FFmpeg 9.0.3 with a different codec/license configuration.
- The system CLI probe reported FFmpeg 9.0.3; `libopenh264` was available, while `libx264` was unavailable. The private FFmpeg 8 build also lacked `libx264`. The probe detected missing executable (exit 2), version mismatch and missing encoder (exit 3), and a present `libopenh264` encoder.
- A Fedora-built binary and libraries failed in official UBI 8.10 (glibc 2.28): the app required `GLIBC_2.32/2.33/2.34`; FFmpeg components required symbols including `GLIBC_2.34/2.35/2.43/2.44`. This is a host-build compatibility failure, not evidence against FFmpeg 8 API compatibility. In-container rebuild and runtime remain `NOT TESTED` by explicit scope.

## Licensing

`ffmpeg -L` identifies GNU LGPL version 2.1 or later. `--disable-gpl`, `--disable-nonfree`, and `--disable-autodetect` were used; no GPL/nonfree option or external codec library was enabled in this private build. The host system FFmpeg package is GPL-enabled and must not be copied into the app bundle.

The project owner has accepted responsibility for coordinating the release/license review following Phase 0. Before distribution, the owner must verify the exact FFmpeg configure flags and enabled codecs, ship the correct license and notices, provide corresponding source/build changes as required, and audit all Rust transitive-crate licenses. Legal sign-off has not been granted and remains deferred to Phases 14/15.

## Consequences and follow-up

- App-private runtime libraries add about 29 MiB to the eventual bundle; final installer size is not measured.
- The Clang 20 requirement must be captured in Linux build/CI configuration. The Clang 23 generation issue is a known toolchain constraint.
- Validate the final loader paths, signatures/notices, and glibc 2.28 build in target OS CI before shipping. Windows and macOS library loading remain `NOT TESTED`.

## Phase 3 implementation note

The Phase 3 `snapclip-ffmpeg` crate is the only product crate that depends on
the exact `rsmpeg = "=0.18.0+ffmpeg.8.0"` requirement. It exposes owned safe
Rust metadata and does not expose FFmpeg structs, pointers, or rsmpeg wrapper
types. Runtime version/configuration/license reporting is provided after the
libraries have loaded; missing shared-library diagnosis remains an external
loader concern.

An empty Matroska fixture exposed a zero-stream precondition bug in the pinned
rsmpeg `AVFormatContextInput::streams()` implementation: it forms a
zero-length slice from FFmpeg's null stream-table pointer and can abort under
Rust's unsafe-precondition checks (`rsmpeg/src/avformat/avformat.rs:226`).
Without changing or patching rsmpeg, `snapclip-ffmpeg` checks the live context's
stream count/table before calling that method and returns `NoStreams` or
`InvalidStreamTable` for invalid boundary states. This workaround is covered
by the Phase 3 empty-container and malformed-media tests; see
[`../ffmpeg-build-configuration.md`](../ffmpeg-build-configuration.md).

The CI workflow now builds FFmpeg 8.0.1 shared libraries on Linux and limits
Windows/macOS build checks to `snapclip-app` and `snapclip-domain`. Remote
workflow execution has not yet been observed; this local code change does not
upgrade any prior `NOT TESTED` compatibility result.
