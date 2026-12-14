# Phase 0 性能予算と測定結果

この文書は[仕様書の暫定目標](../SnapClip_Standard_v1.0_AI_Development_Plan.md)と、Phase 0スパイクで実測した値を分けて記録する。空のUI・FFmpeg CLIの数値を製品全体の性能保証へ外挿しない。

## 仕様書の初期目標

| 指標 | 目標・制約 | Phase 0での扱い |
|---|---:|---|
| 起動後アイドル時メモリ | 150 MiB以下を目標 | UIスモークのみ測定。製品値ではない。 |
| 単一720p H.264プレビュー | 350 MiB以下を目標 | FFmpeg CLI decode processのみ測定。製品Previewは未実装。 |
| 通常の4トラック編集 | 512 MiB以下を目標 | 未測定。timeline未実装。 |
| プレビュー解像度 | 最大1280×720 | 要件維持。 |
| プレビュー用フレームメモリ | 初期上限64 MiB | キュー未実装。実測値なし。 |
| 音声キュー | 100〜250 msを初期候補 | CPAL callback/queue未実装。実測値なし。 |
| プロキシ生成 | 0 | 作成していない。 |
| キュー | 有界。frame数と合計byte数を制限 | 実装・測定なし。後続の設計制約として維持。 |

## eframe Glow / wgpu 空UI

同じソース・release profile・Rust 1.100.1・eframe 0.38.0でrenderer featureだけを切り替えた。X11を有効にした空のlabel UIで、起動8秒後に自動終了する。`first_frame_ms`はAppCreator開始から最初の`ui` callbackまでであり、プロセスcold-start時間ではない。

| 指標 | Glow | wgpu |
|---|---:|---:|
| release binary | 9,823,768 bytes (9.37 MiB) | 17,070,936 bytes (16.28 MiB) |
| First UI callback | 1 ms | 1 ms |
| process peak RSS (`/usr/bin/time -v`) | 68,936 KiB (67.32 MiB) | 76,672 KiB (74.88 MiB) |
| renderer | Mesa OpenGL / Intel HD 520 | Vulkan / Intel HD 520 IntegratedGpu |
| 実行 | 成功 | 成功 |
| normal-edge unique nodes (`cargo tree`, root含む) | 133 | 174 |

wgpu binaryはGlowより7,247,168 bytes大きく、計測した空UI process RSSは7,736 KiB多かった。first-frame値は測定区間が短く、cold startや操作時FPSの比較値ではない。環境はFedora 45、Intel Core i7-6600U 4 logical CPUs、Intel HD Graphics 520、Mesa 26.2.8、OpenGL 4.6、RAM 11 GiB。最低GPU世代は試していない。

## 720p H.264ソフトウェアデコード

| 条件 | 値 |
|---|---|
| Host | Fedora 45 x86_64、glibc 2.44 |
| CPU / RAM / GPU | Intel Core i7-6600U @ 2.60 GHz、4 logical CPUs / 11 GiB / Intel HD Graphics 520 |
| Decoder | アプリ専用FFmpeg 8.0.1、software decode、`-threads 1`、hardware decode指定なし |
| Fixture | MP4、H.264 Constrained Baseline、yuv420p、1280×720、30 fps、20秒、600 frames、7,448,694 bytes |
| Fixture生成 | system FFmpeg 9.0.3、`libopenh264`、3 Mbps、GOP 60、`testsrc2` |
| 出力 | FFmpeg `null` muxer。decode process RSSであり、Snap Clipのメモリではない。 |

同じfixtureを3回読み、全600 frameのdecodeが成功した。

| Run | FFmpeg speed | FFmpeg real time | user CPU | peak RSS |
|---:|---:|---:|---:|---:|
| 1 | 13.7x | 1.460 s | 1.330 s | 23,132 KiB |
| 2 | 13.2x | 1.519 s | 1.385 s | 23,000 KiB |
| 3 | 12.4x | 1.618 s | 1.373 s | 23,132 KiB |

このi7での単一thread結果は20秒素材を各runで実時間より短くdecodeした値である。Core 2 Duo級CPUへの性能予測には使わない。対象CPUでの測定は未実施で、同じスクリプトを対象機で実行する。

## Phase 4 VideoDecoder / preview RGBA変換

Phase 4のintegration testで、生成した1920x1080 H.264 fixture全体を
`VideoDecoder`でdecodeし、各frameを最大1280x720 RGBA8へ縮小した。
計測はdecoder open後に開始するため、`elapsed_ms`はpacket decode・frame変換・
frame返却の区間であり、file open/Probe時間は含まない。

| 条件 | 値 |
|---|---|
| Host | Fedora Linux 45 x86_64、glibc 2.44 |
| CPU / RAM / GPU | Intel Core i7-6600U @ 2.60 GHz、2 cores / 4 logical CPUs、11 GiB / Intel HD Graphics 520（decodeでは未使用） |
| Rust | rustc/cargo 1.100.1、release test binary |
| Decoder | private FFmpeg shared libraries 8.0.1、software decode、FFmpeg default thread設定 |
| Fixture | Matroska H.264、1920x1080、25 fps、25 frames、1秒、165,669 bytes。system FFmpeg 9.0.3 / libopenh264で生成 |
| Output | 最大1280x720、RGBA8。owned frameを1枚ずつ返却し、frame queueなし |

| Run | Decoder elapsed | Process user CPU | Process system CPU | Process wall time | Peak RSS |
|---:|---:|---:|---:|---:|---:|
| 1 | 201 ms | 0.21 s | 0.02 s | 0.25 s | 26,644 KiB |
| 2 | 156 ms | 0.16 s | 0.02 s | 0.19 s | 26,528 KiB |
| 3 | 170 ms | 0.18 s | 0.02 s | 0.21 s | 26,560 KiB |

25 framesに対するdecoder計測の中央値は170 ms（このfixtureでは約147
frames/s）だった。Process peak RSSにはRust test harnessとロード済みFFmpeg
libraryを含み、個別allocationの測定値ではない。最大RGBA出力frameは
3,686,400 bytes（3.52 MiB）。Audio出力は1 chunk 100 ms以下、allocation
64 MiB以下。48 kHz stereo f32では100 ms chunkは38,400 bytes。Phase 4では
再生queueを実装していない。

これは単一hostでのdecoder/API測定であり、旧CPUでのリアルタイム保証ではない。
Core 2 Duo級CPU、他OS、glibc 2.28は引き続き未検証。

## Phase 5 Audio output and mixer

The implementation uses f32 interleaved PCM, a fixed 200 ms SPSC queue, and input/mix blocks capped at 100 ms and 1 MiB. The output queue also has a 1 MiB byte ceiling to reject implausibly high device sample rates rather than attempting an unbounded allocation.

| Condition | Measured / configured value |
|---|---|
| Host | Fedora Linux 45 x86_64, glibc 2.44 |
| CPU / RAM / GPU | Intel Core i7-6600U @ 2.60 GHz, 2 cores / 4 logical CPUs / 11 GiB / Intel HD Graphics 520 (not used by audio output) |
| Audio native dependency | ALSA 1.2.16.1-2.fc45; `alsa-lib-devel` installed |
| Runtime stream | CPAL 0.17.3, `Default Audio Device`, 44,100 Hz, stereo, f32 |
| Queue at 44.1 kHz stereo | 8,820 sample frames; 17,640 f32 samples; 70,560 bytes; exactly 200 ms |
| Queue at 48 kHz stereo | 9,600 sample frames; 19,200 f32 samples; 76,800 bytes; exactly 200 ms |
| Maximum PCM/mix block | 100 ms and 1 MiB; 44.1 kHz stereo 100 ms input is 4,410 frames / 35,280 bytes |
| Test | Opt-in debug integration binary exercised a single-track signal, four-track mix, underrun/silence, pause/resume/stop/reinitialize |
| Whole test-process resource sample | 2.53 s wall, 0.08 s user, 0.03 s system, 4% CPU, 10,604 KiB peak RSS (`/usr/bin/time -v`) |
| FFmpeg | Not loaded or used by the audio hardware test |

The process CPU and RSS values include the Rust test harness and are not an isolated CPAL callback profile, release build baseline, or product idle-memory measurement. No callback-specific profiler or allocation instrumentation was used; callback-only CPU and allocation measurements are `NOT TESTED`. The callback code path was source-reviewed to contain only ring reads, output conversion/zero-fill, and atomics; it has no allocation, lock, log, file I/O, or FFmpeg call. Underflow was exercised on the physical stream and deterministic tests verified zero fill and counters.

Four 100 ms PCM inputs plus one 100 ms mix output account for 176,400 bytes at the measured 44.1 kHz stereo format; adding the 70,560-byte output queue yields about 241 KiB of explicitly bounded audio sample storage, excluding ring metadata and other process allocations. This is a capacity calculation, not an RSS measurement.

The opt-in test passed on this Linux host. CPAL output on macOS 12 and Windows, physical device disconnection/reconnection, release-mode audio CPU, long-duration drift/latency, and old-CPU performance remain unverified. Phase 0 compatibility statuses are not changed by this measurement.

## 測定コマンド

```sh
bash spikes/phase0/scripts/run-gui-smokes.sh
bash spikes/phase0/scripts/bench-h264-decode.sh
SNAPCLIP_RUN_AUDIO_HARDWARE_TESTS=1 cargo test -p snapclip-audio --test hardware_output -- --ignored --nocapture
```

`bench-h264-decode.sh`はsystem FFmpegに`libopenh264` encoderがある場合、固定条件のfixtureを`/tmp`へ生成する。既存のH.264 fixtureを引数に渡すこともできる。

## 方針

- 720pは上限であり、低性能CPUでのリアルタイム保証ではない。specどおり360p/480pへ落とす品質モードと必要に応じたframe間引きを候補として維持する。
- Core 2 Duo級CPU、最小GPU、複数track、操作時frame drop、音声latency、実プロセスの起動cold-startは未測定。
- 64 MiB frame-memory capは初期設計値。音声キューの初期候補100〜250 msからPhase 5では200 msを採用し、Linux実機でunderflowとlifecycleを確認した。OS横断のレイテンシ保証ではない。
- OS全体のRAM使用量とアプリprocess RSSを混同しない。
