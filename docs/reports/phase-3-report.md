# Phase 3 完了レポート

## 1. 実装概要

Phase 3 の FFmpeg wrapper / metadata Probe を実装した。FFI と
`rsmpeg` は `snapclip-ffmpeg` に限定し、上位へ返す API は所有された
Rust 値のみとした。コンテナ形式、全 stream の codec / kind / time
base / PTS / duration / bitrate、video の寸法・pixel format・FPS・SAR /
DAR・display matrix、audio の sample rate・channel layout・sample format、
decoder availability を取得する。`avformat_find_stream_info` の標準
probe budget を使い、packet 全走査・frame decode・PCM 変換は行わない。

`initialize()` / `runtime_info()` は FFmpeg と各リンクライブラリの
version、header/link major version、configuration、license を返す。
動的ライブラリが不足して process 起動前に失敗する場合は API から
成功形で返さず、Linux 用 `ldd` 診断スクリプトで明示する。

異常入力テスト中に、空 Matroska を処理する rsmpeg 0.18.0 の
`AVFormatContextInput::streams()` が `nb_streams == 0` でも null
pointer から空 slice を作り、Rust の安全性チェックで SIGABRT することを
確認した。指定どおり依存の変更・fork・patch はせず、`snapclip-ffmpeg`
側で stream count / table / entry / codec-parameter pointer を検査して
から `streams()` を呼ぶガードを追加した。空 stream は `NoStreams`、
不整合な table は `InvalidStreamTable` として返す。修正後は空 Matroska、
破損 MP4、途中切断 MP4、未知 codec を panic / abort なく処理する。
詳細は [`ffmpeg-build-configuration.md`](../ffmpeg-build-configuration.md)
に記録した。

## 2. 変更ファイル

### 新規

- `crates/snapclip-ffmpeg/Cargo.toml`
- `crates/snapclip-ffmpeg/src/lib.rs`
- `crates/snapclip-ffmpeg/src/error.rs`
- `crates/snapclip-ffmpeg/src/metadata.rs`
- `crates/snapclip-ffmpeg/src/probe.rs`
- `crates/snapclip-ffmpeg/src/runtime.rs`
- `crates/snapclip-ffmpeg/tests/probe.rs`
- `crates/snapclip-ffmpeg/tests/fixtures/README.md`
- `crates/snapclip-ffmpeg/tests/fixtures/generate.sh`
- `crates/snapclip-ffmpeg/scripts/check-linked-libraries.sh`
- `docs/ffmpeg-build-configuration.md`
- `docs/reports/phase-3-report.md`

### 変更

- `Cargo.toml`: `crates/snapclip-ffmpeg` を workspace member に追加。Phase 0
  spike は member にしていない。
- `Cargo.lock`: pinned rsmpeg と推移依存を lock。Cargo の resolved tree では
  38 package が追加された。
- `.github/workflows/ci.yml`: Linux job に Clang 20 / FFmpeg 8.0.1 shared
  build、fixture generation、FFmpeg dependency gates を追加。Windows /
  macOS job は app/domain build のみに限定。
- `docs/dependency-inventory.md`: Phase 3 の crate/native dependency、
  license、MSRV、feature 情報を追記。
- `docs/decisions/0001-ffmpeg-linking.md`: Phase 3 の依存境界と上流
  zero-stream 問題・ガードを追記。

削除なし。fixture binary は `target/phase3-fixtures/` 以下に生成し、
追跡対象にしていない。`spikes/phase0/`、domain/app の実装、および
Phase 0/1 の受け入れ状態は変更していない。

## 3. 依存関係

| 依存 | 変更・用途 | License | Rust / OS 要件 |
|---|---|---|---|
| `rsmpeg = "=0.18.0+ffmpeg.8.0"` (`0.18.0+ffmpeg.8.0`) | 新規 direct dependency。安全な Probe に必要な FFmpeg 8 FFI。`snapclip-ffmpeg` のみで使用。default `ffmpeg8` feature。 | MIT | upstream MSRV Rust 1.81。Linux local build は Rust 1.100.1 / Clang 20 / FFmpeg 8.0.1 で確認。 |
| `rusty_ffmpeg 0.16.7+ffmpeg.8` | rsmpeg の build-time binding/link dependency。 | MIT | package metadata に `rust_version` 宣言なし。Linux local build は Rust 1.100.1 / Clang 20。 |
| `bindgen 0.71.1` / `clang-sys 1.9.1` | 推移 build dependency。Clang 20 の libclang と resource headers を指定。 | BSD-3-Clause / Apache-2.0 | bindgen MSRV Rust 1.70。clang-sys は metadata に MSRV 宣言なし。 |
| FFmpeg 8.0.1 shared libraries | native runtime。`libavformat 62.3.100`, `libavcodec 62.11.100`, `libavutil 60.8.100`, `libswscale 9.1.100`, `libswresample 6.1.100`。 | LGPL 2.1 or later 構成。法務 sign-off ではない。 | Fedora Linux 45 x86_64 で build / load を実測。glibc 2.28、Windows、macOS は **NOT TESTED**。 |
| system FFmpeg CLI 9.0.3 | fixture generation のみ。product runtime へリンク・同梱しない。 | GPL-enabled host build | 現 Fedora x86_64 で使用。CI runner encoder inventory は remote run 未確認。 |

既存 crate の direct dependency を削除・更新していない。Cargo は
`=0.18.0+ffmpeg.8.0` の build metadata は version matching で無視されると
警告するが、仕様の pin を変えず、warning 抑制もしなかった。lock 済み
resolved feature graph は `cargo tree -p snapclip-ffmpeg -e features` で確認。
license 情報は `Cargo.lock` と
[`dependency-inventory.md`](../dependency-inventory.md) を参照。

## 4. テスト

検証環境は Fedora Linux 45 x86_64、rustc/cargo 1.100.1、Clang/libclang
20、private FFmpeg 8.0.1 shared libraries。fixture 用 CLI は system FFmpeg
9.0.3。指定した `LIBCLANG_PATH`、`BINDGEN_EXTRA_CLANG_ARGS`、
`FFMPEG_PKG_CONFIG_PATH`、`PKG_CONFIG_PATH`、`LD_LIBRARY_PATH` を設定した。

| コマンド / 確認 | 結果 |
|---|---|
| `bash crates/snapclip-ffmpeg/tests/fixtures/generate.sh target/phase3-fixtures` | PASS。必要 encoder を先に検査し、11 required categories と空 stream / unknown codec の追加 fixture、manifest を生成。VFR PTS の差異と rotation display matrix を検証。 |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS。Cargo の pinned build-metadata warning は出るが Rust lint は clean。 |
| `cargo test -p snapclip-ffmpeg -- --nocapture` | PASS: unit 4、integration 4。破損・切断・no-stream・unknown-codec で panic / SIGABRT なし。 |
| `cargo test --workspace` | PASS: app 4、domain 10、FFmpeg unit 4、FFmpeg integration 4。 |
| `cargo build --workspace` | PASS |
| `cargo doc --workspace --no-deps` | PASS |
| `cargo tree -p snapclip-domain` | PASS。domain の依存に rsmpeg / FFmpeg なし。 |
| `cargo tree -i rsmpeg` | PASS。逆依存は `snapclip-ffmpeg` のみ。 |
| `cargo tree -p snapclip-ffmpeg -e features` | PASS。rsmpeg の default `ffmpeg8` feature と推移 feature を確認。 |
| `cargo run -p snapclip-app --quiet` | PASS。既存 app smoke test。 |
| `cargo run -p snapclip-app -- --diagnostics` | PASS。外部 CLI FFmpeg 9.0.3 と system library version/configuration を表示。これは private FFmpeg 8 Probe library とは別の CLI。 |
| `check-linked-libraries.sh <Probe test binary>` with private `LD_LIBRARY_PATH` | PASS。avcodec 62、avformat 62、avutil 60、swresample 6、swscale 9 が private FFmpeg prefix から解決。prefix を設定しない場合は `not found` を明示して失敗することも確認。 |
| CI YAML / shell syntax | PASS。Python YAML parser、`bash -n` で確認。 |

Integration test は MP4 H.264/AAC、MOV H.264/AAC、MKV H.264/AAC、AVI
MPEG-4 Part 2、MJPEG、音声のみ MP3、音声のみ WAV、VFR、音声なし、
複数 audio stream、rotation matrix を確認する。異常系は破損 MP4、途中切断
MP4、valid zero-stream Matroska、unknown codec Matroska、missing file。

**未実行:** GitHub Actions remote run、Windows/macOS FFmpeg build/load、
glibc 2.28 runtime、旧CPU、旧macOS等は **NOT TESTED**。Phase 0 の互換性
matrix と Phase 1 の remote Actions pending 状態を変更しない。

## 5. 性能

- 計測: `cargo test -p snapclip-ffmpeg -- --nocapture` 内で、1回 warm-up
  後に MP4 fixture の path open + metadata Probe を25回実行。最終実行は
  90 ms total、平均 **3,618 μs / probe**。
- 条件: Fedora Linux 45 x86_64、Intel Core i7-6600U (2 cores / 4 threads)、
  Intel HD Graphics 520、RAM 11 GiB、FFmpeg library 8.0.1、fixture generator
  CLI 9.0.3。入力は H.264/AAC MP4、160x90、25 fps、1 second、35,394 bytes。
- この値は単一ホストの小さな fixture に対する smoke measurement であり、
  性能閾値や全素材への保証ではない。
- process CPU 使用率・Probe ごとのメモリ・allocation は **NOT MEASURED**。
- bounded queue は Phase 3 にないため **N/A**。
- fixture の生成・manifest 等は `target/phase3-fixtures/` に置き、
  product crate には media binary を含めない。

## 6. 問題点

- **既知の upstream boundary:** pinned rsmpeg 0.18.0 の
  `AVFormatContextInput::streams()` はゼロ件時の null pointer を slice に
  変換し、Rust の runtime unsafe-precondition check で abort する。
  `snapclip-ffmpeg` はメソッド呼び出し前に件数・table pointer・alignment・
  長さ・各 stream / codec-parameter pointer を確認する。依存は変更せず、
  workaround を専用 crate に閉じた。修正前に再現し、修正後の統合テストで
  再検証した。
- rsmpeg Cargo requirement の build metadata warning は既知のまま保持。
  `-D warnings` の lint gate は通過する。
- FFmpeg の入力診断ログは malformed / unknown-codec fixture で stderr に
  出るが、crate は構造化 `ProbeError` または per-stream decoder status を
 返し、process を panic させない。
- FFmpeg 共有ライブラリ不足は process 起動前に失敗し得る。in-process API
  では検出できないため、Linux 外部診断 script を提供。Windows/macOS loader
  未実装。
- system fixture CLI は GPL-enabled だが、fixture 作成専用であり、product
  library/runtime へ導入していない。Release の法務最終 sign-off は未完了。
- Remote Linux CI の FFmpeg source build / apt.llvm.org / runner encoder
  availability は **NOT TESTED**。

## 7. 受け入れ条件

| # | 条件 | 判定 | 根拠 |
|---:|---|---|---|
| 1 | UIなしでファイル path から `MediaInfo` を取得できる | **PASS** | `probe_path(&Path)` を利用する integration tests が複数 container と全 stream metadata を取得。 |
| 2 | 異常ファイルでも app 全体が panic しない | **PASS** | corrupt / truncated / empty Matroska / unknown codec / missing file の integration tests が panic / SIGABRT なしで構造化結果を確認。zero-stream guard の unit test も成功。 |
| 3 | rsmpeg 依存が `snapclip-ffmpeg` 以外に存在しない | **PASS** | `cargo tree -i rsmpeg` は `snapclip-ffmpeg` のみ。domain tree に native dependency なし。 |
| 4 | FFI pointer / FFmpeg struct が上位へ漏れない | **PASS** | public API は crate-owned metadata / error / version values。FFI と rsmpeg の型は private module 実装内に隔離。`cargo doc --workspace --no-deps` 成功。 |

## 8. 次フェーズへの引き継ぎ

- Phase 3 の成果物は safe Probe API、再生成可能な fixture generator / tests、
  FFmpeg build configuration / dependency records。Phase 4 の decoder、
  packet/frame loop、`libswscale` / `libswresample` 変換、PCM出力、
  playback/UI/export は未着手。
- 後続層は `MediaInfo` を必要な domain summary に写す境界を明示し、
  `snapclip-domain` に rsmpeg/FFmpeg dependency を追加しない。
- Empty stream table workaround は `snapclip-ffmpeg` に局所化し、rsmpeg
  dependency の pin を変更しない。rsmpeg 更新時はこの境界テストを維持して
  再評価する。
- FFmpeg loader path の Windows/macOS 実装、glibc 2.28 build/runtime、
  Core 2 Duo 級 CPU、古い macOS、CPAL/macOS 12 は既存どおり
  **NOT TESTED**。Phase 1 remote GitHub Actions も未確認のまま。
- Phase 0 の license review coordinator はプロジェクトオーナー。法務最終
  sign-off と配布 notices / corresponding source audit は Phase 14/15 に
  引き継ぐ。
