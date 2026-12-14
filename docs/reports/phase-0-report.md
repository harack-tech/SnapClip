# Phase 0 完了レポート

## 1. 実装概要

- 実施範囲はPhase 0のみ。製品Rust Workspace、domain、製品UI、timeline、再生キューは作成していない。
- Rust/Cargo 1.100.1を[`rust-toolchain.toml`](../../rust-toolchain.toml)で固定し、全スパイクを`spikes/phase0/`内に隔離した。
- rsmpeg 0.18.0+ffmpeg.8.0とFFmpeg 8.0.1のLinux build・実行は、libclang 20を明示した条件で成功。Clang 23環境でのopaque bindingが原因Aであると確認した。
- eframe 0.38.0のGlow/wgpu、CPAL 0.17.3/0.18.2、外部FFmpeg CLI、H.264 decodeを候補ごとに計測した。
- Linux配布物はFedoraではなくglibc 2.28基準のRHEL 8互換コンテナでbuild・試験する方針を確定した。コンテナ内フル再buildは今回の指示どおり行っていない。
- 成果物と未検証項目は[`compatibility-matrix.md`](../compatibility-matrix.md)、[`performance-budget.md`](../performance-budget.md)、[`phase0-dependency-versions.md`](../phase0-dependency-versions.md)、ADR 3件に記録した。
- **Phase 0受け入れ条件7項目すべてを満たしたわけではない。** 特にWindows/macOS実機とmacOS 12のCPALは未検証であり、本レポート作成時点ではPhase 1の承認も未取得だった。

### Phase 0完了後のオーナー追記

プロジェクトオーナーが条件付きでPhase 1への進行を承認し、ライセンス確認の担当者を引き受けた。上記のPhase 0受け入れ判定は完了時点の履歴として維持する。法務上の最終確認・サインオフはPhase 14/15へ引き継ぐ。Windows/macOS、macOS 12向けCPAL、glibc 2.28互換container内buildは引き続き`NOT TESTED`であり、Phase 1のスケルトンCI結果で置き換えない。

### 2.2.1 互換性ゲート6項目

| # | ゲート | 結果 |
|---:|---|---|
| 1 | Rust 1.100.1 | Fedora 45のRust/Cargo 1.100.1を確認し、スパイクをbuild。Windows/macOS/対象最古Linuxのbuildは未試験。 |
| 2 | eframe 0.38.0 Glow vs wgpu | Fedora 45 / Intel HD 520で両方build・起動。Glowを軽量性優先の候補とした。最低GPU世代は未試験。 |
| 3 | rsmpeg 0.18.0+ffmpeg.8.0 / FFmpeg 8.0.1 | Clang 20 + FFmpeg 8.0.1でbuild・実行PASS。Clang 23 + bindgen 0.71.1では`AVFormatContext` opaque化が発生し18件のRust compile error。Clang 20条件付きPASS。 |
| 4 | FFmpeg 8固定 / FFmpeg 9追従禁止 | system FFmpeg 9.0.3はCLI probe対象に限定。FFmpeg 8共有ライブラリとはSONAMEが異なり、preview用に混在させない。自動更新なし。 |
| 5 | CPAL / macOS 12 | 0.18.2資料の最低OS macOS 14.2は目標と衝突。0.17.3はLinuxでのみ試験し、macOS 12最低要件は未確定。ゲート未達。 |
| 6 | CPAL Linux ALSA依存 | `alsa-lib-devel`導入済み。両candidateのLinux buildとALSA出力device列挙に成功。音声stream再生は未試験。 |

### Phase 0の13項目

| # | 結果と根拠 |
|---:|---|
| 1 | Linux hostでRust 1.100.1をpin・build。Windows/macOS/最低対象Linuxは`NOT TESTED`。 |
| 2 | eframe 0.38.0のGlow/wgpu binary・起動・GPUを比較。詳細は性能予算とADR 0002。最低GPUは`NOT TESTED`。 |
| 3 | rsmpeg + FFmpeg 8.0.1を実コンパイル・実行。Clang 20条件付きPASS、Clang 23は`KNOWN ISSUE`。 |
| 4 | Linux共有ライブラリloaderを試験。Windows/macOS loaderは`NOT TESTED`。 |
| 5 | app-private共有ライブラリとOS管理system FFmpegのサイズ・ABI・codec/license差を比較。 |
| 6 | preview FFmpegはapp-privateを選択候補として決定。製品用RPATH/installerは未実装。 |
| 7 | CLI未検出、major不一致、encoder不足/存在をprobe。負の結果は明示エラーと非0終了codeで報告。 |
| 8 | CPAL 0.18.2のmacOS 14.2要件と0.17.3資料を調査。Linux runtimeだけPASS、macOS 12 build/runは`NOT TESTED`。 |
| 9 | Fedora hostでのRust/GUI/FFmpeg/CPAL試験のみ。Windows 10/11、Debian/Ubuntu最低対象、macOS 12は`NOT TESTED`。 |
| 10 | UBI 8.10 / glibc 2.28でFedora host成果物の実行失敗を確認。配布用は互換container内buildとする方針を決定。container内build成果物は`NOT TESTED`。 |
| 11 | i7-6600Uで720p H.264 software decodeを3回測定。Core 2 Duo級は`NOT TESTED`とし、再現scriptを用意。 |
| 12 | `cargo tree`で候補featureごとの依存数を比較。eframe default featureを無効化し、非同期runtimeの追加なし。 |
| 13 | private FFmpegのLGPL 2.1-or-later構成、configure flags、codec、system GPL buildとの差を記録。完了時点では人間のlicense reviewer未指名（後日、オーナーが担当を引受け。法務sign-offは未完）。 |

## 2. 変更ファイル

### 新規

- `.gitignore`
- `rust-toolchain.toml`
- `docs/compatibility-matrix.md`
- `docs/performance-budget.md`
- `docs/phase0-dependency-versions.md`
- `docs/decisions/0001-ffmpeg-linking.md`
- `docs/decisions/0002-gui-renderer.md`
- `docs/decisions/0003-audio-backend.md`
- `docs/reports/phase-0-report.md`
- `spikes/phase0/README.md`
- `spikes/phase0/ffmpeg8-rsmpeg/Cargo.toml`, `Cargo.lock`, `src/main.rs`
- `spikes/phase0/gui-renderer/Cargo.toml`, `Cargo.lock`, `src/main.rs`
- `spikes/phase0/cpal-versions/Cargo.toml`, `Cargo.lock`, `src/main.rs`
- `spikes/phase0/ffmpeg-cli-probe/Cargo.toml`, `Cargo.lock`, `src/main.rs`
- `spikes/phase0/scripts/bench-h264-decode.sh`
- `spikes/phase0/scripts/build-rsmpeg-linux.sh`
- `spikes/phase0/scripts/run-gui-smokes.sh`
- `spikes/phase0/scripts/test-macos-cpal.sh`
- `spikes/phase0/scripts/test-ubi8-runtime.sh`
- `spikes/phase0/scripts/test-windows-cpal.ps1`

### 変更・削除

- 既存仕様書は変更していない。
- 既存ファイルの内容変更・削除なし。製品Workspace/Cargo manifestは作成していない。
- `target/` build outputsは`.gitignore`対象。

## 3. 依存関係

- **製品crateの追加/削除/更新: なし。**
- Phase 0 spikeのみ: `rsmpeg = "=0.18.0+ffmpeg.8.0"` (MIT, Rust 1.81)、transitive `rusty_ffmpeg 0.16.7+ffmpeg.8` (MIT)。`bindgen 0.71.1` (BSD-3-Clause, Rust 1.70) と`clang-sys 1.9.1`がbuild時に使用される。
- GUI spike: `eframe = "=0.38.0"` (MIT OR Apache-2.0, crate MSRV 1.95)。候補featureはGlowとwgpuを個別に有効化。重要transitive候補は`glow 0.17.0`と`wgpu 30.0.2` (MIT OR Apache-2.0, Rust 1.87)。
- Audio spike: CPAL 0.17.3 (Apache-2.0; manifest MSRV 1.78、README backend MSRVはCoreAudio 1.80/ALSA 1.82)と0.18.2 (Apache-2.0; MSRV 1.85)。0.18.2 CoreAudioはmacOS 14.2最低要件。いずれも製品採用未決定。
- FFmpeg 8.0.1共有ライブラリは外部build。`--disable-gpl --disable-nonfree --disable-autodetect --enable-shared --disable-static --enable-pic`。`ffmpeg -L`表示はGNU LGPL 2.1以降。system FFmpeg 9.0.3はGPL-enabledで、app-private bundle候補にしない。
- Linux CPAL build dependencies: Fedora `alsa-lib-devel`/`alsa-lib` 1.2.16.1-2.fc45。Windows/macOS要件・runtimeは未試験。
- version詳細とlockfile数は[`phase0-dependency-versions.md`](../phase0-dependency-versions.md)。ライセンス全件監査と人間の法務確認は未完了。

## 4. テスト

### 実行済み

| Command / test | 結果 |
|---|---|
| `rustc --version`; `cargo --version` | PASS: rustc 1.100.1、cargo 1.100.1。 |
| `bash spikes/phase0/scripts/build-rsmpeg-linux.sh` | PASS: release build・実行、`FFmpeg H.264 decoder: h264`。Clang 20とprivate FFmpeg 8.0.1。 |
| `cargo check --manifest-path spikes/phase0/cpal-versions/Cargo.toml --no-default-features --features candidate-both` | PASS: CPAL両候補compile。 |
| `cargo run --manifest-path spikes/phase0/cpal-versions/Cargo.toml --no-default-features --features candidate-both --quiet` | PASS: ALSA host、各versionで22 output devices。 |
| `bash spikes/phase0/scripts/run-gui-smokes.sh` | PASS: Glow / wgpu build・自動終了。wgpuはVulkan Intel HD 520を選択。 |
| `cargo build --manifest-path spikes/phase0/ffmpeg-cli-probe/Cargo.toml --release` | PASS: 標準libraryのみでbuild。 |
| CLI probe: missing path / expected 8 / `libx264` | 期待どおり`CLI_NOT_FOUND`、exit 2。 |
| CLI probe: `/usr/bin/ffmpeg 8 libx264` | 期待どおりsystem 9.0.3のversion mismatchとencoder不足、exit 3。 |
| CLI probe: `/usr/bin/ffmpeg 9 libopenh264` | PASS: version・encoder検出、exit 0。 |
| CLI probe: private FFmpeg 8.0.1 / `libx264` | 期待どおりencoder不足、exit 3。 |
| CLI probe: 余分な引数 | 明示的な`CLI_PROBE_ERROR`、exit 1を確認。 |
| `bash spikes/phase0/scripts/bench-h264-decode.sh` | PASS: 600 frames全てdecode、3 trials。値は5節。 |
| `bash spikes/phase0/scripts/test-ubi8-runtime.sh <host-built binary> <private lib dir>` | 既知のnegative test。exit 1、UBI 8.10/glibc 2.28で不足GLIBC symbolsを報告。 |
| `cargo tree` feature別精査 | Glow 133、wgpu 174 unique normal nodes (root含む)。CPAL/FFmpeg8も候補とfeatureを記録。`tokio`/`async-std`なし。 |
| `bash -n spikes/phase0/scripts/*.sh` | PASS: 全Phase 0 Bash scriptの構文を確認。 |
| `cargo fmt --manifest-path spikes/phase0/ffmpeg-cli-probe/Cargo.toml -- --check` | BLOCKED: pinned Rust 1.100.1 toolchainに`cargo-fmt` componentがなく、format checkを実施できなかった。導入はしていない。 |

初回試行で修正した問題: eframe 0.38.0の`App` APIは`update()`ではなく`ui()`で、最初のスモークコードはcompile errorになったためAPIに合わせて修正。rsmpegの再実行では`FFMPEG_PKG_CONFIG_PATH`が不足し`No linking method set`となったため、build script仕様どおりの変数を設定して成功。OpenH264 fixture生成時に`baseline`という無効なencoder profile名を指定したため、encoder helpに従い`constrained_baseline`へ直して測定を完了した。依存バージョン変更はない。

Clang 23 + bindgen 0.71.1の過去ログでは、`AVFormatContext`のfield accessに関する18 Rust errorsを確認。Clang 20生成bindingは`AVFormatContext` 74 fields、`AVBitStreamFilter` 3 fields。`SwrContext`はFFmpeg APIで意図的にopaque。`avfft.h`不在警告はbuild scriptが出すが、FFmpeg 8.0.1にそのheaderがなく、今回のClang 20実行を妨げなかった。

### 未実行・未検証

- Windows 10/11のRust/eframe/FFmpeg DLL/CPAL build・run。
- macOS 12のCPAL 0.17.3 build・run。macOS 14.2要件の0.18.2はmacOS 12では採用候補外。
- macOS 10.15/10.13のdeployment target build・run。
- Debian 11 / Ubuntu 20.04最低対象のbuild・runtime。
- glibc 2.28 container内でのFFmpeg/Rustフルbuildと、その成果物のruntime。
- Core 2 Duo級CPUと最低GPUでの実測。
- 実音声stream再生、実素材の全Tier 1 format再生、timeline/multitrack workload。
- product installer、RPATH/`@rpath`/Windows DLL directoryの配布検証。

理由は対象OS・CPUがこの機械にない、またはPhase 0で製品実装をしないため。対応する手順はcompatibility matrixとspike scriptsに記録し、未検証を`PASS`扱いしていない。

## 5. 性能

| Test | 測定値 |
|---|---|
| Glow空UI | binary 9,823,768 bytes、first UI callback 1 ms、peak RSS 68,936 KiB |
| wgpu空UI | binary 17,070,936 bytes、first UI callback 1 ms、peak RSS 76,672 KiB |
| H.264 decode run 1 | speed 13.7x、real 1.460 s、user 1.330 s、peak RSS 23,132 KiB |
| H.264 decode run 2 | speed 13.2x、real 1.519 s、user 1.385 s、peak RSS 23,000 KiB |
| H.264 decode run 3 | speed 12.4x、real 1.618 s、user 1.373 s、peak RSS 23,132 KiB |

計測条件: Fedora 45 x86_64 / glibc 2.44、Intel Core i7-6600U 2.60 GHz / 4 logical CPUs、RAM 11 GiB、Intel HD Graphics 520 / Mesa 26.2.8、FFmpeg 8.0.1 decoder。fixtureはsystem FFmpeg 9.0.3 `libopenh264`で作ったH.264 Constrained Baseline/yuv420p/1280×720/30fps/20秒/600 frames/7,448,694 bytes。decodeは`-threads 1`、hardware decodeなし、null output。

UI値は空スモーク、decode値は別プロセスのCLIである。どちらも製品全体のメモリ予算ではない。queue容量は未実装・未測定。仕様書の64 MiB video frame cap、100〜250 ms audio queue、150/350/512 MiB memory目標は変更せず、達成済みとは扱わない。測定詳細とfallback方針は[`performance-budget.md`](../performance-budget.md)。

## 6. 問題点

- macOS 12 CPAL gateが未達。0.18.2は公称minimum 14.2、0.17.3の12対応は未証明。
- Fedora hostで作成したバイナリはUBI 8.10/glibc 2.28で動かない。配布用成果物を互換container内でbuildする必要がある。container内build成果物は未検証。
- Windows/macOS/Linux最低対象のOS matrixと、Core 2 Duo級CPU・最低GPUの測定が未完。
- 最終FFmpeg loader path/installerは未実装。Linuxでは`LD_LIBRARY_PATH`によるspike loadのみ確認。
- Phase 0完了時点ではFFmpeg codec/configurationとRust cratesのライセンス配布物をrelease/legal担当が監査しておらず、担当者も未割当だった。オーナーが後続の確認担当を引き受けたが、法務レビュー/サインオフは未完了。
- CPALスパイクはdevice列挙までで、streamや音声callbackを試験していない。
- rsmpeg manifestではCargoがsemver build metadataをversion比較に使わない旨のwarningを出す。指定版は維持し、Cargo.lockで固定した。
- 配布判断の制約・既知問題は隠さず、互換性マトリクスに記載した。

## 7. 受け入れ条件

| # | 条件 | 判定 | 根拠 |
|---:|---|---|---|
| 1 | Rust 1.100.1で全必須targetのbuild可否が記録されている | **FAIL** | toolchain pinとLinux host buildは完了。Windows/macOS/最低Linuxのbuildは`NOT TESTED`であり、全targetの可否は確定していない。 |
| 2 | rsmpegとFFmpegの対応版が実compileで確認されている | **PASS (条件付き)** | FFmpeg 8.0.1とrsmpeg 0.18.0+ffmpeg.8.0はClang 20/Linuxでbuild・run成功。Clang 23では生成bindingの既知問題。 |
| 3 | macOS 12向けCPAL候補と最低OSが検証されている | **FAIL** | macOS 12実機なし。CPAL 0.18.2の公称最低OSは14.2、0.17.3は未試験。 |
| 4 | 旧Linux glibc環境の実行方針が決まっている | **PASS (方針のみ)** | Linux配布用FFmpeg/Rustをglibc 2.28互換container内でbuild/testする。container内成果物の実行は`NOT TESTED`。 |
| 5 | FFmpeg共有libraryの配布方式が決まっている | **PASS (候補決定)** | previewはapp-private shared libraries、exportは別CLI。Linux loader以外と最終installerは未検証。 |
| 6 | 低性能CPU向けpreview品質方針が決まっている | **PASS (方針のみ)** | Core 2 Duo実測は未実施。specの360p/480p fallback・必要時frame dropを維持し、再現benchmark scriptを用意。 |
| 7 | license確認担当と確認項目が記録されている | **FAIL** | LGPL/GPL構成と確認項目は記録したが、human release/legal reviewerの個人名が未割当で、法務確認も未完。 |

**総合判定:** Phase 0の成果物と試験記録は作成したが、受け入れ条件1・3・7が未達のため、Phase 0を受け入れ済みとは宣言しない。Phase 1には進まない。

**判定時点に関する追記:** 上記のFAILと総合判定はPhase 0レポート作成時点の結果である。その後、プロジェクトオーナーが条件付きでPhase 1を承認し、ライセンス確認担当を引き受けた。これはPhase 0時点の記録を遡及変更するものではなく、法務最終サインオフも示さない。

## 8. 次フェーズ（Phase 1）への引き継ぎ

- Phase 1開始前にWindows 10/11、macOS 12、Linux最低対象のbuild/run計画を決め、未試験targetの結果を補う。
- macOS 12でCPAL 0.17.3をbuild・runし、最低OSと実audio streamを確認する。未確認のまま採用しない。
- Linux配布用FFmpeg/RustをRHEL 8互換glibc 2.28 container内でbuildし、UBI 8.10 runtime testを再実行する。Fedora host成果物をそのまま配布しない。
- Core 2 Duo級CPUと最低GPUでbenchmark script / GUI smokeを実行し、360p/480p fallbackを実測で決める。
- オーナーが担当者となり、FFmpeg source/license/notices/configurationとCargo.lock推移依存を確認する。法務最終サインオフはPhase 14/15で行う。
- FFmpeg app-private loader pathをLinux/Windows/macOSで検証してから製品用binding・Workspaceへ進む。
- eframeはGlowを軽量性優先の候補、CPALは0.17.3を未承認候補として引き継ぐ。仕様変更・依存更新は人間承認なしに行わない。
- このレポート作成を含め、Phase 1以降の実装は未着手。
