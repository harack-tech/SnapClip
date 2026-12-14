# ADR 0003: CPAL audio backend

- Status: CPAL 0.17.3 selected for Phase 5 implementation; macOS 12 and Windows acceptance gates remain open.
- Candidates: CPAL 0.17.3 and 0.18.2.

## Context and results

Both versions were pinned as optional dependencies in an isolated Phase 0 spike. With Rust 1.100.1 and Fedora 45 ALSA development files, both compiled and ran. The probe selected the ALSA host and enumerated 22 output devices for each version. It did not create an audio stream or play sound.

| Version | Declared Rust requirement | macOS information | Linux result |
|---|---|---|---|
| 0.17.3 | Manifest MSRV 1.78; README lists backend-specific MSRVs (CoreAudio 1.80, ALSA 1.82) | README does not declare a minimum macOS version. This is not proof of macOS 12 support. | `cargo check` and ALSA output-device enumeration PASS |
| 0.18.2 | MSRV 1.85 | README states CoreAudio minimum macOS 14.2, conflicting with the macOS 12+ product floor. | `cargo check` and ALSA output-device enumeration PASS |

Both versions declare Apache-2.0. The host has `alsa-lib-devel` 1.2.16.1-2.fc45 and `alsa-lib` 1.2.16.1-2.fc45.

### Phase 5 implementation evidence

The project owner selected CPAL 0.17.3 as the first product implementation candidate. The `snapclip-audio` crate uses the default output device's native sample rate, prefers stereo then mono and f32 then i16/u16, and places CPAL behind a fixed 200 ms SPSC queue. On Fedora Linux 45, the opt-in hardware test created and ran a CPAL stream on `Default Audio Device` at 44,100 Hz, stereo, f32. It sent both a single-track signal and a four-track mix, observed underrun silence, and exercised pause/resume/stop/reinitialize without a panic. This is Linux-only evidence and does not establish macOS 12 or Windows support.

## Decision

Do not adopt CPAL 0.18.2 as the macOS 12 default. Use CPAL 0.17.3 for the Phase 5 implementation, but do not claim it supports macOS 12 until it has been built and run on macOS 12. Linux playback evidence is accepted only for the measured Fedora host.

## Consequences and follow-up

- Run `bash spikes/phase0/scripts/test-macos-cpal.sh 12` on macOS 12 with Rust 1.100.1; run separate passes on macOS 10.15/10.13 only if those deployment targets remain in scope.
- Run `powershell -ExecutionPolicy Bypass -File spikes/phase0/scripts/test-windows-cpal.ps1` on Windows 10 and Windows 11.
- Test device removal/reconnection and stream error reporting on supported physical systems.
- Callback process CPU/RSS were measured only as part of the opt-in Linux smoke process; a callback-only profiler was not used.
- Preserve the specification's fixed-capacity audio queue and callback rules (no blocking, allocation, or logging). The selected initial queue is 200 ms; adjust only after latency and underrun measurements.
