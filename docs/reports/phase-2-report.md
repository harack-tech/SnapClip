# Phase 2 完了レポート

## 1. 実装概要

Phase 2のDomainモデル・時間型・プロジェクト構造を実装しました。Phase 3以降のcrateやUI、FFmpeg/audio処理、ファイル保存、Undo/Redoは追加していません。

- Implemented all 11 Phase 2 items: domain project/media/track/clip values; typed video/audio tracks; ordered multi-track projects; clips referencing media IDs; same-track overlap rejection and cross-track overlap allowance; derived clip duration/end; checked rational frame and source-time conversion; distinct source PTS/time-base values; explicit validation errors; video compositing order and audio mute/gain state; and versioned, human-readable JSON.
- `MediaTime` uses nonnegative `u64` nanoseconds. `FrameRate` is a reduced positive ratio; `TimeBase` retains its supplied positive ratio; signed stream PTS remains separate and negative PTS cannot convert silently to project time.
- JSON schema version 1 is required. Unknown versions and unknown fields are rejected, and full project validation runs after parsing and before serialization.
- `docs/domain-model.md` records invariants, the stable v1 probe-summary shape, conversion/rounding behavior, ordering, and deferred work.
- Phase 0 compatibility evidence and `NOT TESTED` states were not modified. Phase 1 remote GitHub Actions remains pending as recorded in its report.

## 2. 変更ファイル

### 新規

- `crates/snapclip-domain/src/clip.rs`
- `crates/snapclip-domain/src/error.rs`
- `crates/snapclip-domain/src/gain.rs`
- `crates/snapclip-domain/src/ids.rs`
- `crates/snapclip-domain/src/media.rs`
- `crates/snapclip-domain/src/project.rs`
- `crates/snapclip-domain/src/serialization.rs`
- `crates/snapclip-domain/src/tests.rs`
- `crates/snapclip-domain/src/time/frame_rate.rs`
- `crates/snapclip-domain/src/time/media_time.rs`
- `crates/snapclip-domain/src/time/mod.rs`
- `crates/snapclip-domain/src/time/stream_timestamp.rs`
- `crates/snapclip-domain/src/track.rs`
- `docs/domain-model.md`
- `docs/reports/phase-2-report.md`

### 変更

- `crates/snapclip-domain/Cargo.toml`: approved JSON dependencies and minimal features.
- `crates/snapclip-domain/src/lib.rs`: public domain API exports and test module.
- `Cargo.lock`: locked direct and transitive dependency graph.
- `docs/dependency-inventory.md`: Phase 2 dependency, feature, license, MSRV, and archive-size records.

削除なし。ルートWorkspaceのmember/exclude設定、`spikes/phase0/`、Phase 0文書、Phase 1 app実装は変更していません。

## 3. 依存関係

| Crate | 変更 | 用途 | License | Upstream Rust / OS要件 | Features |
|---|---|---|---|---|---|
| `serde = 1.0.230` | 追加（domainのみ） | Domain型のSerialize/Deserialize | MIT OR Apache-2.0 | Rust 1.71、native OS dependencyなし | defaults off、`derive`, `std`; archive 83,171 bytes |
| `serde_json = 1.0.157` | 追加（domainのみ） | schema version付きhuman-readable JSON | MIT OR Apache-2.0 | Rust 1.71、native OS dependencyなし | defaults off、`std`; archive 160,492 bytes |

Workspace toolchainはRust 1.100.1のままです。source archiveサイズはcrates.io配布アーカイブ値であり、コンパイル後バイナリやインストールサイズではありません。`serde_json`を使わない場合、標準ライブラリにJSON実装がないため手書きserializer/parserが代替になりますが、形式保守と検証の誤りリスクが増えるため、オーナー承認済みのSerde構成を採用しました。

`cargo tree -p snapclip-domain`で確認したlock済みtransitive crate: `serde_core 1.0.230`, `serde_derive 1.0.230`, `proc-macro2 1.0.107`, `quote 1.0.47`, `syn 3.0.10`, `unicode-ident 1.0.27`, `itoa 1.0.19`, `memchr 2.8.4`, `zmij 1.0.23`。feature treeではdirect依存の指定どおり`serde`の`derive,std`と`serde_json`の`std`を確認。GUI、FFmpeg、CPAL、native library、async runtimeは含まれません。法務上の最終license sign-offは引き続きPhase 14/15へ引き継ぎます。

## 4. テスト

### 実行済み（Fedora Linux 45 x86_64、rustc/cargo 1.100.1）

| コマンド/確認 | 結果 |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test -p snapclip-domain` | PASS: 10 tests（仕様の9グループ＋JSON/schema支援テスト）、failures 0。 |
| `cargo test --workspace` | PASS: app 4 tests、domain 10 tests、doc-tests 0 failures。 |
| `cargo build --release -p snapclip-domain` | PASS |
| `cargo tree -p snapclip-domain` / `cargo tree -p snapclip-domain -e features` | PASS: direct/transitive依存とfeatureを記録。 |
| `cargo tree -p snapclip-app` | PASS: appは従来どおり外部crateなし。 |
| `cargo run -p snapclip-app --quiet` | PASS: 通常起動・終了code 0。 |
| `cargo run -p snapclip-app -- --diagnostics` | PASS: Fedora host、FFmpeg CLI 9.0.3、build configuration/library情報を報告。Phase 2ではapp sourceを変更していない。 |

仕様の9テスト群は、空Project、Video/Audio Track操作、Clip配置/移動、同一Track重複、異なるTrack重複、trim/split、8種の指定FPS、負値/不正比/範囲/overflow、VFR raw PTS保持を網羅。追加のJSON round-trip/schema/未知field/不正probe metadata確認も成功しました。

### 未実行

- Windows/macOSのdomain build/test、およびGitHub Actions実行: **NOT TESTED**。この検証ではLinux hostのみを使用。Phase 1レポートのremote Actions未確認状態を維持しています。
- Phase 0から引き継いだmacOS/旧OS、CPAL/macOS 12、Core 2 Duo級CPU、glibc 2.28環境: **NOT TESTEDのまま**。Phase 2の型・JSONテスト結果で互換性状態を変更していません。
- Project JSONのfilesystem read/write、migration、FFmpeg probe、音声処理、UI、Undo/Redo: Phase 2の対象外のため未実装・未実行。

## 5. 性能

- メモリ: **NOT MEASURED**。domain処理の常駐アプリ統合や実編集workloadを計測していません。
- CPU: **NOT MEASURED**。Phase 2 unit testsは性能benchmarkではありません。
- キュー容量: **N/A**。domain crateにqueueやworkerはありません。
- 計測条件: runtime性能測定なし。Fedora 45 x86_64、rustc/cargo 1.100.1でrelease buildを実行。
- 補助的なサイズ確認: `target/release/libsnapclip_domain.rlib` は2,128,474 bytes。これはrelease Rust library artifactのサイズで、最終アプリのbinary/install sizeや起動memoryの測定値ではありません。`snapclip-app`はdomainにリンクしていないため、serdeを含む製品binaryサイズの増分は**NOT MEASURED**です。

## 6. 問題点

- Phase 2のlocal品質ゲートと9テスト群は成功し、既知の未解決コード不具合はありません。
- `MediaTime`の`u64` nanosecond表現には型由来の上限（約584.5年）がある。これは新たな製品duration制限ではなく表現可能範囲であり、加減算と変換では明示的にoverflowを返します。
- `LinearGain`はlinear `f32`で、有限・非負のみを検証します。上限、dB表現、audio processingはPhase 2では定義していません。
- JSONは初期schema version 1のみで、unknown field/versionを拒否します。migrationと実ファイル保存は後続Phaseが必要です。
- ProbeSummary/Fingerprintは外部層が供給するメタデータ値です。検出、hash計算、ファイルアクセスを実装していません。
- Phase 1 remote GitHub ActionsとPhase 0の未検証OS/CPU/audio/glibc条件は未解決のままです。Domain crate追加でPASSへ変更していません。

## 7. 受け入れ条件

| # | 条件 | 判定 | 根拠 |
|---:|---|---|---|
| 1 | domainがegui/rsmpeg/cpalに依存しない | **PASS** | `cargo tree -p snapclip-domain`にSerde系以外のdomain依存なし。GUI/FFmpeg/audio/native/async crateを含まない。 |
| 2 | マルチトラックProjectを作成・検証・シリアライズできる | **PASS** | multi-track/clip配置・track order・参照・overlap・duration検証とJSON round-trip/schema検証を含む10 domain testsが成功。 |
| 3 | 時刻計算に浮動小数点の累積誤差を持ち込まない | **PASS** | project timeは整数nanoseconds、FPS/time_base変換はchecked rational integer演算とties-to-even rounding。絶対frame indexとVFR PTS保持のテストが成功。 |

## 8. 次フェーズへの引き継ぎ

- Domain APIと`docs/domain-model.md`を参照し、後続層は`Project`/`Track`/`Clip`/time型の不変条件を迂回しないこと。
- Phase 2ではJSON文字列変換だけを実装した。ファイルI/O、atomic save、relink、migrationは後続のproject/persistenceフェーズで扱う。
- Phase 3以降のFFmpeg/media/audio/UI/playback/export/timeline-history crateは未作成であり、このレポートで実装済みと扱わない。
- Phase 1 remote GitHub Actions条件は引き続き未確認。Phase 0の`NOT TESTED`環境も互換性記録上の状態を維持する。
- Phase 0 license reviewerはプロジェクトオーナーが担当し、法務最終sign-offはPhase 14/15に引き継ぐ。
