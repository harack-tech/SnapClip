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

## 測定コマンド

```sh
bash spikes/phase0/scripts/run-gui-smokes.sh
bash spikes/phase0/scripts/bench-h264-decode.sh
```

`bench-h264-decode.sh`はsystem FFmpegに`libopenh264` encoderがある場合、固定条件のfixtureを`/tmp`へ生成する。既存のH.264 fixtureを引数に渡すこともできる。

## 方針

- 720pは上限であり、低性能CPUでのリアルタイム保証ではない。specどおり360p/480pへ落とす品質モードと必要に応じたframe間引きを候補として維持する。
- Core 2 Duo級CPU、最小GPU、複数track、操作時frame drop、音声latency、実プロセスの起動cold-startは未測定。
- 64 MiB frame-memory capと100〜250 ms audio queueは初期設計値のまま。Phase 0ではqueueを実装せず、測定済み容量として扱わない。
- OS全体のRAM使用量とアプリprocess RSSを混同しない。
