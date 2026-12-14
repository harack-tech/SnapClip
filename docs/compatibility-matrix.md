# Phase 0 互換性マトリクス

この表は [開発計画](../SnapClip_Standard_v1.0_AI_Development_Plan.md) の7.5に従い、確認できた環境・機能の組み合わせだけを評価する。ある環境での `PASS` を、別OS・別CPU・配布用ビルドの保証に読み替えない。

状態の定義:

- `PASS`: 実機/VMで試験済み
- `BUILD ONLY`: コンパイルだけ確認
- `KNOWN ISSUE`: 既知問題あり
- `NOT TESTED`: 未検証
- `UNSUPPORTED`: 非対応

## 実測した開発機

| 項目 | 実測値 |
|---|---|
| OS / ABI | Fedora Linux 45 Workstation, x86_64, glibc 2.44 |
| Rust / Cargo | rustc 1.100.1, cargo 1.100.1 |
| CPU | Intel Core i7-6600U @ 2.60 GHz, 4 logical CPUs |
| RAM | 11 GiB total |
| GPU | Intel HD Graphics 520 (Skylake GT2), Mesa 26.2.8 |
| 描画 | OpenGL 4.6 via X11/XWayland; wgpu selected Vulkan IntegratedGpu adapter |
| Audio build dependencies | `alsa-lib-devel` 1.2.16.1-2.fc45, `alsa-lib` 1.2.16.1-2.fc45 |
| System FFmpeg CLI | ffmpeg-free 9.0.3-1.fc45; GPL-enabled package build |
| Spike FFmpeg | FFmpeg 8.0.1, shared LGPL build at `$HOME/.local/snapclip-deps/ffmpeg-8.0.1` |
| Clang used for rsmpeg | clang 20.1.8; libclang 20.1 at `/usr/lib64/llvm20/lib64`; resource headers at `/usr/lib/clang/20/include` |

`rust-toolchain.toml` pins the toolchain, but this machine has only `x86_64-unknown-linux-gnu` installed. Windows and Apple targets were not cross-built.

## 機能別結果

| 対象 | 状態 | 実測・根拠 |
|---|---|---|
| Rust 1.100.1 / Linux x86_64 | `PASS` | `rustc`, `cargo`を確認し、rsmpeg、eframe、CPAL、CLIスパイクをビルド。 |
| eframe 0.38.0 / Glow / Fedora 45 | `PASS` | X11経由の起動・描画・自動終了に成功。GPUはIntel HD 520。 |
| eframe 0.38.0 / wgpu / Fedora 45 | `PASS` | VulkanのIntel HD 520 IntegratedGpuで起動・描画・自動終了に成功。 |
| eframeの最低GPU要件 | `NOT TESTED` | HD 520での成功は第二世代Core i5相当やCore 2 Duo級GPUの実測ではない。 |
| Waylandネイティブ描画 | `NOT TESTED` | UIスパイクはX11機能だけを有効化し、Waylandセッション内のXWaylandで試験。 |
| rsmpeg 0.18.0+ffmpeg.8.0 / FFmpeg 8.0.1 / Clang 20 | `PASS` | 固定版でreleaseビルドと実行に成功し、`h264`デコーダーを取得。成功条件にClang 20明示指定を含む。 |
| rsmpeg / Clang 23 | `KNOWN ISSUE` | bindgen 0.71.1の生成で`AVFormatContext`が`_address`のみとなり、フィールド参照を含む18件のRustコンパイルエラー。Clang 20で解消。 |
| FFmpeg 8共有ライブラリ / Linux loader | `PASS` | `FFMPEG_PKG_CONFIG_PATH`でリンクし、`LD_LIBRARY_PATH`にアプリ専用prefixを指定してロード。`ldd`はFFmpeg 8のSONAMEを表示。 |
| 製品用Linux RPATH / app-private bundle | `NOT TESTED` | スパイクは`LD_LIBRARY_PATH`で検証。最終RPATH・インストーラーは実装していない。 |
| Windows 10/11のFFmpeg DLLロード | `NOT TESTED` | Windows機・MSVCツールチェーンなし。 |
| macOS 12のFFmpeg dylibロード | `NOT TESTED` | macOS実機なし。 |
| system FFmpeg 9のlibav*をrsmpeg 8へ流用 | `UNSUPPORTED` | FFmpeg 8は`libavcodec.so.62`等、system FFmpeg 9は`.so.63`等。ABI互換を仮定しない。 |
| 外部CLIが見つからない場合の検出 | `PASS` | Rust `Command`スパイクで`CLI_NOT_FOUND`、終了コード2を確認。 |
| 外部CLIの版不一致検出 | `PASS` | system FFmpeg 9.0.3を期待major 8で試験し、`CLI_VERSION_MISMATCH`を出力。 |
| 外部CLIのencoder不足検出 | `PASS` | system / private FFmpegで未搭載の`libx264`を指定し、`ENCODER_UNAVAILABLE`、終了コード3を確認。system CLIの`libopenh264`利用可も確認。 |
| CPAL 0.17.3 / Linux ALSA (Phase 0 baseline) | `PASS` | Rust 1.100.1でcheck・実行。ALSA hostから22 output devicesを列挙。Phase 5のstream再生結果は専用行に記録。 |
| CPAL 0.18.2 / Linux ALSA | `PASS` | Rust 1.100.1でcheck・実行。ALSA hostから22 output devicesを列挙。音声streamの再生は未試験。 |
| CPAL 0.17.3 / Fedora 45 default audio stream | `PASS` | `snapclip-audio` opt-in hardware test created and ran on `Default Audio Device`, 44,100 Hz stereo f32; single-track and four-track signals consumed. |
| CPAL 0.17.3 / Linux queue underrun and silence fill | `PASS` | Physical stream reported underrun; callback produced zero samples for unavailable queue data. Deterministic ring tests also verify whole-write backpressure and counters. |
| CPAL 0.17.3 / pause-resume-stop-reinitialize | `PASS` | Fedora 45 hardware smoke test completed lifecycle transitions and asserted rendered-frame clock reset on stop. |
| CPAL callback-only CPU profile | `NOT TESTED` | `/usr/bin/time -v` measured the whole 2.53 s debug hardware-test process (0.08 s user, 0.03 s system, 10,604 KiB peak RSS); it does not isolate callback CPU or represent release-process RSS. |
| CPAL device disconnection / reconnect | `NOT TESTED` | Stream error callback maps backend errors to failed health, but physical removal/reconnect was not simulated. |
| CPAL 0.18.2 / macOS 12 | `KNOWN ISSUE` | crate READMEのCoreAudio最低OSはmacOS 14.2で、macOS 12+目標と不一致。macOS 12での実ビルド・実行は未試験。 |
| CPAL 0.17.3 / macOS 12 | `NOT TESTED` | Linux stream success is not extrapolated. READMEにmacOS最低OSの明示がなく、macOS 12での実ビルド・実行結果もない。 |
| Windows 10/11のCPAL | `NOT TESTED` | `spikes/phase0/scripts/test-windows-cpal.ps1`を用意。Phase 5はLinux実機のみ。 |
| GitHub Actions remote CI | `NOT TESTED` | WorkflowにLinux ALSA prerequisitesとWindows/macOS audio-crate build checksを追加。Remote workflowは未実行。 |
| Debian 11 / Ubuntu 20.04+ | `NOT TESTED` | Fedora上でのビルド結果を最低対象へ外挿しない。 |
| Fedoraホストで作ったFFmpeg/Rust成果物をUBI 8.10で実行 | `KNOWN ISSUE` | UBIのglibc 2.28で実行失敗。要求不足シンボルに`GLIBC_2.32/2.33/2.34/2.44`等を確認。image digestと詳細は下記。 |
| UBI 8互換コンテナ内で作った成果物の実行 | `NOT TESTED` | Phase 0ではコンテナ内フル再ビルドを行わない。後続Phase用の方針・runtime試験スクリプトを用意。 |
| i7-6600Uでの720p H.264ソフトウェアデコード | `PASS` | 20秒/600 frameの固定素材を1 threadで3回測定。条件・値は[性能予算](performance-budget.md)。 |
| Core 2 Duo級CPUでの720pデコード | `NOT TESTED` | 対象CPUなし。`scripts/bench-h264-decode.sh`を実機で実行する手順を用意。 |
| macOS 10.15 / 10.13 | `NOT TESTED` | 独立したdeployment target・実機試験が必要。 |

## glibc 2.28の観測と方針

`registry.access.redhat.com/ubi8/ubi:8.10` (image digest `sha256:dc3acdbc00435d332646ecd3741c236a997842661176efb9563161a52e346594`) のglibcは`2.28-251.el8_10.55`だった。Fedora 45 / glibc 2.44上で作成したアプリ専用FFmpeg 8.0.1とrsmpeg実行ファイルをread-only mountして起動すると、loaderが不足シンボルを報告して失敗した。ログにはアプリ側の`GLIBC_2.32`、`GLIBC_2.33`、`GLIBC_2.34`、FFmpeg側の`GLIBC_2.34`、`GLIBC_2.35`、`GLIBC_2.43`、`GLIBC_2.44`要求が含まれる。

これはFedoraで作った成果物のRHEL 8実行成功を否定する実測であり、FFmpeg 8 API互換性の否定ではない。Linux配布用のFFmpeg・Rust成果物はFedoraホストで作らず、RHEL 8互換コンテナ（UBI 8 / AlmaLinux 8 / Rocky Linux 8等、glibc 2.28基準）内でビルド・試験する。コンテナ内ビルド成果物はまだ`NOT TESTED`であり、Phase 1/14/15へ引き継ぐ。

再現コマンド:

```sh
bash spikes/phase0/scripts/test-ubi8-runtime.sh \
  spikes/phase0/ffmpeg8-rsmpeg/target/release/phase0-ffmpeg8-rsmpeg \
  "$HOME/.local/snapclip-deps/ffmpeg-8.0.1/lib"
```

このコマンドにFedoraホスト成果物を渡すと、上記の既知失敗を再現する。RHEL 8互換コンテナ内でビルドした成果物を渡したときの成功はまだ確認していない。

## 対象外・未保証

- 製品Workspace、domain、UI、timeline、再生キューは作成していない。
- GUIスパイクはX11上の空UIのみ。操作性能、実プロジェクト負荷、Waylandネイティブ、最低GPUは未試験。
- CPAL 0.17.3のLinux stream生成・再生・underflow・pause/resume/stop/reinitializeをPhase 5で確認。macOS 12/Windows、device disconnection、callback-only performance profilingは未試験。
- Tier 1候補codecのうち、実デコード測定したのはH.264 Constrained Baseline素材のみ。他codecの列挙は実ファイル再生保証ではない。
