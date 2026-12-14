# Phase 0 spikes

このディレクトリにはPhase 0の互換性・サイズ・動作確認コードだけを置く。製品Workspace、domain、UI、timeline、再生キューは含めない。各Rust spikeは個別manifestとlockfileを持つ。`target/`はgitignore対象。

## Reproduction

Run commands from the repository root.

### rsmpeg + FFmpeg 8.0.1

Fedora host用にClang 20 / libclang 20とアプリ専用FFmpeg prefixを指定する:

```sh
bash spikes/phase0/scripts/build-rsmpeg-linux.sh
```

Default prefix: `$HOME/.local/snapclip-deps/ffmpeg-8.0.1`. Script uses `LIBCLANG_PATH=/usr/lib64/llvm20/lib64`, `BINDGEN_EXTRA_CLANG_ARGS=-isystem /usr/lib/clang/20/include`, and `FFMPEG_PKG_CONFIG_PATH=<prefix>/lib/pkgconfig`. This is a host spike, not the RHEL 8 distribution build.

### eframe renderer

```sh
bash spikes/phase0/scripts/run-gui-smokes.sh
```

The spike uses eframe 0.38.0, `default-features = false`, `default_fonts`, and X11. It self-closes after eight seconds. `first_frame_ms` is not full process startup time.

### CPAL candidates

```sh
cargo check --manifest-path spikes/phase0/cpal-versions/Cargo.toml \
  --no-default-features --features candidate-both
cargo run --manifest-path spikes/phase0/cpal-versions/Cargo.toml \
  --no-default-features --features candidate-both
```

On macOS 12, run candidates separately with:

```sh
bash spikes/phase0/scripts/test-macos-cpal.sh 12
```

On Windows 10/11, run:

```powershell
powershell -ExecutionPolicy Bypass -File spikes/phase0/scripts/test-windows-cpal.ps1
```

The probe enumerates output devices; it does not create/play an audio stream.

### Export CLI behavior

```sh
cargo build --manifest-path spikes/phase0/ffmpeg-cli-probe/Cargo.toml --release
spikes/phase0/ffmpeg-cli-probe/target/release/phase0-ffmpeg-cli-probe \
  /path/to/missing-ffmpeg 8 libx264
spikes/phase0/ffmpeg-cli-probe/target/release/phase0-ffmpeg-cli-probe \
  /usr/bin/ffmpeg 8 libx264
spikes/phase0/ffmpeg-cli-probe/target/release/phase0-ffmpeg-cli-probe \
  /usr/bin/ffmpeg 9 libopenh264
```

The tested outputs are explicit: missing CLI returns 2; incompatible major/missing encoder returns 3; matching major and available encoder returns 0.

### 720p H.264 decode

```sh
bash spikes/phase0/scripts/bench-h264-decode.sh
```

The script records host CPU/RAM/GPU and FFmpeg version, creates a fixed H.264 Constrained Baseline fixture when system FFmpeg has `libopenh264`, and runs three single-thread software-decode trials. A fixture path may be passed as the first argument.

### glibc 2.28 runtime

```sh
bash spikes/phase0/scripts/test-ubi8-runtime.sh \
  <rsmpeg-binary> <ffmpeg-lib-directory>
```

Fedora-host artifacts are expected to fail in UBI 8.10; this was observed. The future distribution artifact must be built inside a glibc 2.28-compatible environment before this runtime test can pass. Phase 0 did not run that full container rebuild.
