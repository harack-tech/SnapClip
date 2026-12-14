# Contributing

## Toolchain

Install Rust 1.100.1 with the `rustfmt` and `clippy` components. The repository pins this toolchain in `rust-toolchain.toml`; do not update it without an explicit compatibility review.

If Cargo commands are unavailable in your shell, add rustup's bin directory:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## Local quality checks

Run these commands from the repository root:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
cargo tree -p snapclip-domain
cargo run -p snapclip-app --quiet
cargo run -p snapclip-app -- --diagnostics
```

The normal executable is a Phase 1 startup scaffold and intentionally has no product UI or editing behavior. `--diagnostics` opts into writing version/build/target information and the external `ffmpeg -version` result to stderr. FFmpeg is optional at this stage; the diagnostic output reports when it is unavailable.

## Scope and dependencies

The product workspace currently contains only `snapclip-app` and the minimal `snapclip-domain`. Keep domain independent of GUI, FFmpeg, audio, and platform frameworks. Do not add a dependency or async runtime for convenience; document purpose, alternatives, binary-size impact, license, MSRV, supported OS, maintenance, and selected features before proposing a new crate.

Phase 0 spike manifests under `spikes/phase0/` are excluded from the product workspace and retain their own lockfiles. Do not move them into product crates or change their versions as part of Phase 1.

Phase 1 must not introduce Phase 2 domain models (`Project`, `Track`, `Clip`, or `MediaTime`), UI, timeline, serialization, playback, or media processing.
