# Product dependency inventory

## Product crates

| Crate | Direct external dependencies | Native dependencies | Reason |
|---|---|---|---|
| `snapclip-app` | None | None | Startup scaffold, typed errors, and opt-in diagnostics use the Rust standard library. |
| `snapclip-domain` | `serde = 1.0.230`, `serde_json = 1.0.157` | None | Typed project serialization; defaults disabled, with only `serde` `derive,std` and `serde_json` `std`. |
| `snapclip-ffmpeg` | `rsmpeg = 0.18.0+ffmpeg.8.0` (exact requirement) | FFmpeg 8.0.1 shared libraries; Clang/libclang 20 required for bindgen | Safe, isolated media probing and FFmpeg runtime diagnostics. |
| `snapclip-audio` | `cpal = 0.17.3`, `ringbuf = 0.4.8`, `snapclip-domain` | Linux: ALSA development headers/libraries; Windows/macOS use CPAL's native backend | Device output, bounded PCM queue, timeline mixer, and audio diagnostics. |

### Phase 2 dependency details

| Crate | Purpose / alternative | License | Upstream MSRV / platform | Source archive | Enabled direct features |
|---|---|---|---|---:|---|
| `serde 1.0.230` | Typed serialization derives and value encoding; handwritten serialization would add format-specific maintenance and validation risk. | MIT OR Apache-2.0 | Rust 1.71; no native OS dependency | 83,171 bytes | `derive`, `std`; defaults disabled |
| `serde_json 1.0.157` | Human-diffable versioned JSON; the standard library has no JSON implementation. | MIT OR Apache-2.0 | Rust 1.71; no native OS dependency | 160,492 bytes | `std`; defaults disabled |

These are exact-pinned and are not enabled in the app crate. Archive sizes are crates.io source archive sizes, not compiled or installed-size measurements. The workspace remains pinned to Rust 1.100.1, so that is the project toolchain requirement despite the dependencies' lower upstream MSRV. The locked transitive graph and resolved feature tree are recorded in `Cargo.lock` and the Phase 2 report. Phase 2 added no async runtime or optional backend feature.

### Phase 3 dependency details

| Crate | Purpose | License | Upstream MSRV / platform | Native requirement | Features |
|---|---|---|---|---|---|
| `rsmpeg 0.18.0+ffmpeg.8.0` | FFmpeg 8 FFI wrapper, isolated to `snapclip-ffmpeg` | MIT | Rust 1.81; project Rust toolchain remains 1.100.1 | FFmpeg 8.0 shared libraries, pkg-config, Clang/libclang 20 for bindings | Default `ffmpeg8` feature |
| `rusty_ffmpeg 0.16.7+ffmpeg.8` | Build-time bindings / FFmpeg linking for rsmpeg | MIT | No `rust_version` declared in package metadata; built with project Rust 1.100.1 on Linux | FFmpeg 8.0 headers/libraries and Clang/libclang 20 | Transitive build dependency; `ffmpeg8` |

The exact requirement retains the FFmpeg version in Cargo's build metadata;
Cargo emits its documented warning that semver build metadata is ignored for
version matching. No dependency version was changed to suppress that warning.
Resolved licenses, versions, native versions, and the known zero-stream
upstream boundary are further documented in
[`ffmpeg-build-configuration.md`](ffmpeg-build-configuration.md).

### Phase 5 dependency details

| Crate | Purpose / alternative | License | Upstream MSRV / platform | Source archive | Enabled direct features |
|---|---|---|---|---:|---|
| `cpal 0.17.3` | Native audio-device discovery and output streams; platform-specific APIs would duplicate backend and device-lifecycle work. | Apache-2.0 | Package MSRV 1.78; README lists ALSA 1.82 and CoreAudio 1.80. macOS 12 runtime support remains unverified. | 153,337 bytes | Defaults disabled; no optional features enabled. Target-selected native backends still build (ALSA on Linux, WASAPI on Windows, CoreAudio on macOS). |
| `ringbuf 0.4.8` | Lock-free SPSC PCM handoff; a handwritten lock-free ring would add memory-ordering risk. | MIT OR Apache-2.0 | No `rust-version` declared in package metadata; builds with project Rust 1.100.1. | 31,980 bytes | Defaults disabled; `alloc` only. |

`snapclip-audio` also depends on the internal `snapclip-domain` crate for `MediaTime`, `Track`, and `Clip`. The resolved Linux feature tree includes `alsa 0.11.0`, `alsa-sys 0.4.0`, `libc 0.2.191`, `dasp_sample 0.11.0`, and `crossbeam-utils 0.8.23`; CPAL's ALSA backend requires `alsa-lib-devel` when building on Linux. `cargo tree -p snapclip-audio -e features` shows no active Tokio or async-std runtime. Reverse dependency checks confirm CPAL and ringbuf are referenced only by `snapclip-audio`, and rsmpeg only by `snapclip-ffmpeg`. Versions and features are from the committed `Cargo.lock`; archive sizes are source archives, not installed or compiled-size measurements.

## Phase 0 candidate records and current status

These records preserve the Phase 0 evaluation; some candidates were adopted by product crates in later phases.

| Candidate | Phase 0 purpose | Current product status |
|---|---|---|
| eframe 0.38.0, Glow/wgpu | Renderer comparison | Not added to product workspace; remains isolated under `spikes/phase0/`. |
| rsmpeg 0.18.0+ffmpeg.8.0 / rusty_ffmpeg 0.16.7+ffmpeg.8 | FFmpeg 8 API and binding spike | Product dependency is isolated to `snapclip-ffmpeg`; the original spike remains separate. |
| CPAL 0.17.3 / 0.18.2 | Audio backend compatibility spike | CPAL 0.17.3 is used only by `snapclip-audio`; the isolated version-comparison spike remains. macOS 12 evidence remains `NOT TESTED`. |
| Rust standard-library CLI probe | Phase 0 missing/version/encoder behavior | Remains isolated under `spikes/phase0/`; app diagnostics report external CLI version/build configuration and library versions, but do not implement export or encoder checks. |

The Phase 0 package versions, licenses, MSRV notes, feature trees, and compatibility evidence remain documented in [`phase0-dependency-versions.md`](phase0-dependency-versions.md). No blanket dependency update was performed.

## CI actions

GitHub Actions uses `actions/checkout` and `dtolnay/rust-toolchain` to check out the source and install the pinned toolchain. These are CI actions, not Cargo dependencies; the workflow grants read-only repository-content permission.
