# ADR 0003: CPAL candidate

- Status: No final CPAL version approved; macOS 12 acceptance gate remains open.
- Candidates: CPAL 0.17.3 and 0.18.2.

## Context and results

Both versions were pinned as optional dependencies in an isolated Phase 0 spike. With Rust 1.100.1 and Fedora 45 ALSA development files, both compiled and ran. The probe selected the ALSA host and enumerated 22 output devices for each version. It did not create an audio stream or play sound.

| Version | Declared Rust requirement | macOS information | Linux result |
|---|---|---|---|
| 0.17.3 | Manifest MSRV 1.78; README lists backend-specific MSRVs (CoreAudio 1.80, ALSA 1.82) | README does not declare a minimum macOS version. This is not proof of macOS 12 support. | `cargo check` and ALSA output-device enumeration PASS |
| 0.18.2 | MSRV 1.85 | README states CoreAudio minimum macOS 14.2, conflicting with the macOS 12+ product floor. | `cargo check` and ALSA output-device enumeration PASS |

Both versions declare Apache-2.0. The host has `alsa-lib-devel` 1.2.16.1-2.fc45 and `alsa-lib` 1.2.16.1-2.fc45.

## Decision

Do not adopt CPAL 0.18.2 as the macOS 12 default. Retain 0.17.3 as a test candidate only; do not claim it supports macOS 12 until it has been built and run on macOS 12. Neither candidate is approved for the product from Linux-only evidence.

## Consequences and follow-up

- Run `bash spikes/phase0/scripts/test-macos-cpal.sh 12` on macOS 12 with Rust 1.100.1; run separate passes on macOS 10.15/10.13 only if those deployment targets remain in scope.
- Run `powershell -ExecutionPolicy Bypass -File spikes/phase0/scripts/test-windows-cpal.ps1` on Windows 10 and Windows 11.
- Test stream creation, playback, device change, and shutdown separately. The current spike only enumerates output devices.
- Preserve the specification's fixed-capacity audio queue, 100–250 ms initial latency candidate, and callback rules (no blocking, allocation, or logging); none are implemented or measured in Phase 0.
