# Phase 5 Completion Report

## 1. Implementation overview

Added the `snapclip-audio` crate with native output-device discovery, supported-format selection, validated f32 interleaved PCM blocks, a time-aligned four-track mixer, bounded SPSC output, CPAL playback control, and atomic diagnostics. The callback reads the ring, converts or zero-fills output, and updates atomic counters; it performs no allocation, lock acquisition, logging, file I/O, or FFmpeg call.

The selected output uses the device's native sample rate, prefers stereo then mono, and prefers f32 then i16/u16. Track and Clip linear gains are summed and hard-clipped. The initial queue is fixed at 200 ms; input/mix chunks are limited to 100 ms and 1 MiB. Output queue allocation is capped at 1 MiB. The opt-in Linux hardware test played both a single-track signal and a four-track mix, then exercised underrun silence and stream lifecycle.

No Phase 6 playback coordinator, A/V synchronization, seek control, UI, project I/O, or export behavior was implemented.

## 2. Changed files

**New**

- `crates/snapclip-audio/Cargo.toml`
- `crates/snapclip-audio/src/{device,diagnostics,error,lib,mixer,output,pcm}.rs`
- `crates/snapclip-audio/tests/hardware_output.rs`
- `docs/reports/phase-5-report.md`

**Modified**

- `Cargo.toml`, `Cargo.lock`
- `.github/workflows/ci.yml`
- `docs/compatibility-matrix.md`
- `docs/decisions/0003-audio-backend.md`
- `docs/dependency-inventory.md`
- `docs/performance-budget.md`

**Deleted:** None.

## 3. Dependencies

| Dependency | Use | License | Upstream MSRV / platform | Features |
|---|---|---|---|---|
| `cpal = 0.17.3` | Device enumeration and native audio output | Apache-2.0 | Package MSRV 1.78; documented ALSA backend MSRV 1.82 and CoreAudio 1.80. macOS 12 support remains unverified. | Exact pinned; default features disabled; no optional features enabled. OS target backend remains selected by CPAL. |
| `ringbuf = 0.4.8` | SPSC PCM handoff | MIT OR Apache-2.0 | No upstream `rust-version` declared; built with project Rust 1.100.1. | Exact pinned; defaults disabled; `alloc` only. |
| `snapclip-domain` | `MediaTime`, `Track`, `Clip`, and gain types | Internal | Workspace Rust 1.100.1 | Path dependency. |

Linux resolves CPAL's ALSA backend (`alsa 0.11.0`, `alsa-sys 0.4.0`) and requires ALSA development headers/libraries. The active audio dependency tree contains no Tokio or async-std runtime. Reverse trees show CPAL and ringbuf only under `snapclip-audio`, and rsmpeg only under `snapclip-ffmpeg`. No dependency was added to `snapclip-domain` or `snapclip-ffmpeg`.

The pre-existing Cargo warning about `rsmpeg = "=0.18.0+ffmpeg.8.0"` semver build metadata remains unchanged.

## 4. Tests

Build and test commands requiring native dependencies used the Phase 0/3/4 Linux environment: Rust 1.100.1, Clang/libclang 20, FFmpeg 8.0.1 pkg-config paths and `LD_LIBRARY_PATH`; Phase 3 fixtures were supplied through `SNAPCLIP_TEST_FIXTURE_DIR`.

| Command / test | Result |
|---|---|
| `cargo fmt --all` | PASS |
| `cargo fmt --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS: 48 passed, 0 failed; one opt-in hardware test ignored by default |
| `cargo build --workspace` | PASS |
| `cargo run -p snapclip-app --quiet` | PASS |
| Local YAML parse of `.github/workflows/ci.yml` | PASS |
| `cargo test -p snapclip-audio` | PASS: 15 passed; opt-in hardware test ignored by default |
| `SNAPCLIP_RUN_AUDIO_HARDWARE_TESTS=1 cargo test -p snapclip-audio --test hardware_output -- --ignored --nocapture` | PASS on local Fedora device: single-track and four-track output, underrun, pause/resume/stop/reinitialize |
| Dependency tree and reverse dependency checks | PASS; CPAL/ringbuf/rsmpeg boundaries preserved; no active async runtime in audio tree |
| Physical device disconnect/reconnect | NOT TESTED; no safe simulated disconnect was available |
| Remote GitHub Actions / Windows / macOS CI | NOT TESTED; workflow definition was updated but not remotely executed |

## 5. Performance

| Measurement condition | Result |
|---|---|
| Host | Fedora Linux 45 x86_64, glibc 2.44 |
| CPU / RAM / GPU | Intel Core i7-6600U @ 2.60 GHz, 2 cores / 4 logical CPUs / 11 GiB / Intel HD Graphics 520 (not used by audio) |
| Audio backend | ALSA 1.2.16.1-2.fc45; `alsa-lib-devel` installed |
| Device stream | `Default Audio Device`, 44,100 Hz, stereo, f32 |
| Queue at 44.1 kHz stereo | 8,820 frames / 70,560 bytes / 200 ms |
| Queue at 48 kHz stereo | 9,600 frames / 76,800 bytes / 200 ms |
| 100 ms PCM input at 44.1 kHz stereo | 4,410 frames / 35,280 bytes |
| Test-process resource sample | Debug hardware-test process: 2.53 s wall, 0.08 s user, 0.03 s system, 4% CPU, 10,604 KiB peak RSS (`/usr/bin/time -v`) |
| FFmpeg | Not loaded or used by the audio test |

The CPU and RSS sample is for the entire debug test process, not an isolated CPAL callback profile or release/product memory baseline. Callback-only CPU and allocation instrumentation are `NOT TESTED`. The source-level callback path contains only ring reads, output conversion/zero-fill, and atomic updates. Four 100 ms PCM inputs plus one mix output and the output ring represent about 241 KiB of explicitly bounded sample storage at the measured device format; this is a capacity calculation, not process RSS.

## 6. Issues and compatibility risks

- CPAL 0.17.3 stream creation and output are verified only on the measured Fedora Linux host. macOS 12, Windows, and device removal/reconnection remain unverified; do not infer support from Linux.
- Callback-only CPU profiling, allocation instrumentation, long-duration latency/drift, and release-mode performance remain unmeasured.
- The output ring and each PCM/mix block are capped at 1 MiB. Unusually high sample-rate/channel configurations that exceed this limit are rejected rather than allocated.
- Phase 0 `NOT TESTED` items remain unchanged, including macOS deployment targets, Windows, Core 2 Duo-class CPUs, and glibc 2.28. Phase 1 remote Actions remain unverified.
- The known rsmpeg semver build-metadata warning remains; its dependency pin was not changed.

## 7. Acceptance conditions

| Phase 5 condition | Result | Evidence |
|---|---|---|
| Four-track equivalent audio can be mixed and output. | **PASS** | Deterministic four-track mixer test and opt-in physical four-track playback both passed on the local Linux device. |
| The callback does not block, allocate, or log. | **PASS** | Callback path reviewed: SPSC nonblocking reads, sample conversion/zero-fill, and atomics only. Callback-specific dynamic allocation profiling was not performed. |
| Audio output failure does not panic the process. | **PASS** | Device/config/stream creation and play/pause failures return typed errors; the CPAL error callback only marks atomic health as failed. Hardware lifecycle test completed without panic. Physical disconnection was not simulated. |

## 8. Handoff to Phase 6

The owner-selected defaults are CPAL 0.17.3, ringbuf 0.4.8, a fixed 200 ms queue, device-native sample rate, stereo-preferred/mono-fallback output, linear gains with hard clipping, and producer-side backpressure without overwrite/drop. The `AudioOutput` rendered-frame counter is available as a future audio clock source, while playback state, synchronization, command channels, seek handling, and bounded cross-worker queues remain unimplemented and belong to later phases.

Before claiming cross-platform audio support, run the existing CPAL procedures on macOS 12 and Windows and exercise device disconnection/reconnection. Preserve the existing `NOT TESTED` compatibility records and the unexecuted remote CI status.
