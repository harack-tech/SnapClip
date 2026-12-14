# Phase 1 完了レポート

## 1. 実装概要

Phase 1のWorkspace・ビルド基盤・品質ゲートを実装しました。Phase 2以降のモデル、FFmpeg/audio/UIクレート、timeline、再生機能は追加していません。

仕様の10項目:

1. Workspaceを作成し、membersを`snapclip-app`と`snapclip-domain`のみに限定。Phase 0の4 spike packageをexclude。
2. Rust 1.100.1を維持し、`rustfmt`/`clippy`コンポーネントをtoolchain pinに記録。
3. edition 2021 / resolver 2に統一し、root `Cargo.lock`を生成。
4. 製品crateに外部dependencyを追加せず、一覧を記録。
5. 最小appと空のdomain crateのみ作成。
6. app-local typed errorと標準ライブラリによる診断出力を追加。診断は`--diagnostics`明示時のみ。
7. GitHub ActionsにLinux fmt/Clippy/test/build/run gateを定義。
8. Windows/macOS workspace build jobを定義。これらのremote jobは未実行。
9. 不要なfeature flagを追加せず、GUI/FFmpeg/audio dependencyを有効化していない。
10. Cargo package version、任意のbuild/commit metadata、OS/architecture、external FFmpeg CLI version/build configuration/library versionsを診断可能にした。FFIなし。

プロジェクトオーナーをlicense review担当者としてPhase 0レポートとFFmpeg ADRに追記しました。法務最終サインオフはPhase 14/15へ延期し、Phase 0時点の受け入れ判定は履歴として維持しています。

## 2. 変更ファイル

### 新規

- `Cargo.toml`, `Cargo.lock`
- `.github/workflows/ci.yml`
- `CONTRIBUTING.md`
- `docs/dependency-inventory.md`
- `docs/reports/phase-1-report.md`
- `crates/snapclip-app/Cargo.toml`, `crates/snapclip-app/src/main.rs`
- `crates/snapclip-domain/Cargo.toml`, `crates/snapclip-domain/src/lib.rs`

### 変更

- `rust-toolchain.toml`: Rust 1.100.1は維持し、rustfmt/clippy componentsを追加。
- `docs/decisions/0001-ffmpeg-linking.md`: ownerがlicense reviewを担うことと、法務sign-offのPhase 14/15延期を記録。
- `docs/reports/phase-0-report.md`: Phase 0時点の判定を保持したまま、後日の条件付き承認・owner担当決定を追記。

削除なし。`docs/`の他の既存ファイルと`spikes/phase0/`は変更していません。Git remoteは未設定で、既存ファイルを含むworktreeの表示はuntrackedです。ファイルのstage/commitはしていません。

## 3. 依存関係

- 製品crateに追加した外部Rust crate: **なし**。
- `snapclip-app`と`snapclip-domain`はいずれもRust標準ライブラリのみ。domainの`cargo tree`に外部依存はありません。
- Rust MSRV/toolchain: 1.100.1。edition 2021 / resolver 2。
- eframe、rsmpeg/rusty_ffmpeg、CPAL、FFmpeg FFI、async runtimeは追加していません。Phase 0候補はspike manifest内に隔離しています。
- license一覧とPhase 0候補との差分は[`dependency-inventory.md`](../dependency-inventory.md)に記録。

## 4. テスト

### 実行済み（Fedora 45 x86_64 / Rust 1.100.1）

| コマンド/確認 | 結果 |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS: app 4 tests passed、domain 0 tests、doc-tests 0 tests。 |
| `cargo build --workspace` | PASS |
| `cargo build --workspace --all-targets` | PASS |
| `cargo tree -p snapclip-domain` | PASS: domainのみ、外部crateなし。 |
| `cargo tree -p snapclip-app` | PASS: appのみ、外部crateなし。 |
| `cargo run -p snapclip-app --quiet` | PASS: 最小起動、終了code 0。通常起動は無出力。 |
| `cargo run -p snapclip-app -- --diagnostics` | PASS: version、target、Fedora system FFmpeg 9.0.3 version/configuration/library情報を出力。 |
| compile-time metadata注入 + `--diagnostics` | PASS: build numberとcommitを表示。 |
| FFmpegをPATHから除外して`--diagnostics` | PASS: `ffmpeg_cli=not_detected`を明示。 |
| `--unexpected`を指定 | PASS: 明示エラーをstderrへ出し、exit 1。 |
| 4つのPhase 0 manifestで`cargo metadata --no-deps` | PASS: root workspaceから独立したmanifestとして認識。 |
| CI YAMLのPyYAML parse/構造確認 | PASS。`actionlint`は未導入のため未実行。 |

### 未実行

- GitHub Actions workflow自体、およびWindows/macOS runnerのbuild check: **NOT TESTED**。Git remoteが設定されておらず、Actions runを起動できないため。CI YAMLの構文とjob構成はローカルで確認。
- Windows/macOS product build/runtime、macOS 12 CPAL、glibc 2.28 container build/runtime: **NOT TESTED**。今回のCIはPhase 1の標準ライブラリのみのskeleton buildであり、Phase 0の互換性主張を更新しない。

## 5. 性能

- メモリ: **NOT MEASURED**。製品UIやmedia processingは未実装。
- CPU: **NOT MEASURED**。実処理workloadはない。
- キュー容量: **N/A**。Phase 1ではqueueを作成していない。
- 計測条件: 性能測定は実施せず。Phase 0の実測値・仕様上限は変更していません。

## 6. 問題点

- Linuxのローカルquality gatesはすべて通過しましたが、GitHub Actions実行は未確認です。Windows/macOSのbuild checkもremote CI実行待ちです。
- `snapclip-app`はPhase 1の起動/診断scaffoldであり、UIや編集機能はありません。
- Phase 0から引き継いだmacOS/旧OS、CPAL/macOS 12、Core 2 Duo級CPU、glibc 2.28 container buildの状態は引き続き`NOT TESTED`です。
- Phase 0 license reviewerはownerが担当を引き受けましたが、法務レビュー/最終サインオフは未完了です。
- 既知のRust/FFmpeg/CPAL互換性懸念に対する依存バージョン変更はありません。

## 7. 受け入れ条件

| # | 条件 | 判定 | 根拠 |
|---:|---|---|---|
| 1 | 全workspace crateが空実装でもbuild可能 | **PASS（Linux host）** | `cargo build --workspace --all-targets`成功。Windows/macOSの実buildは未確認。 |
| 2 | CIのformat、Clippy、testが通る | **FAIL（remote CI未確認）** | 対応するLinuxコマンドはすべてlocalでPASS。GitHub Actions workflowは定義済みだがremote実行はまだない。 |
| 3 | Rust versionが自動更新されない | **PASS** | `rust-toolchain.toml`を1.100.1に固定し、componentsのみ追加。 |
| 4 | domainに不要なGUI/FFmpeg/audio依存がない | **PASS** | `cargo tree -p snapclip-domain`はdomainのみ。両product crateとも外部依存なし。 |

**総合判定:** Phase 1の実装とlocal validationは完了しましたが、条件2はGitHub Actions実行結果待ちのため、全受け入れ条件を満たしたとは判定しません。workflow成功を確認するまで次フェーズを開始しません。

## 8. 次フェーズへの引き継ぎ

- GitHub Actionsを実行し、Linux quality gatesおよびWindows/macOS skeleton build checksの結果を確認する。失敗時は原因を修正して再実行する。
- workflow結果がPASSになるまでPhase 1受け入れ条件2は未達として扱う。
- Phase 0の`NOT TESTED`対象（macOS 12 CPAL、glibc 2.28 container、旧OS/CPU等）は互換性マトリクス上の状態を維持する。Phase 1 CIのskeleton buildでPASSに変更しない。
- Phase 2の`Project`/`Track`/`Clip`/`MediaTime`は未実装。Phase 2に進む判断はPhase 1 CI結果と受け入れ確認の後に行う。
- Ownerによるlicense確認の担当は割当済み。法務最終確認はPhase 14/15へ引き継ぐ。
