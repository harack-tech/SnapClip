# Phase 4 完了レポート

## 1. 実装概要

既存の`snapclip-ffmpeg` crate内に単一素材向けのVideoDecoderとAudioDecoderを追加した。FFmpegのopen、stream-info、demux、packet送信、frame受信、EOF flush、`libswscale`、`libswresample`は同crate内に隔離し、公開APIは所有されたRust値のみを返す。

- Videoはraw frame PTSとstream time_baseを保持し、欠損PTSは`None`とする。coded orientationを維持し、最大1280×720へアスペクト比を保ってfitし、upscaleせずRGBA8へ変換する。
- Audioはinterleaved f32を返す。出力rateは設定可能で未指定時はsource rate、出力layoutはStereo既定・Mono/Stereo選択式とし、5.1入力のStereo downmixを確認した。AudioChunkは開始timestamp、rate、channel数、sample framesを持ち、1 chunkあたり100 ms以下。
- packet/frameのEAGAIN、EOF、decoder/resampler flushを処理し、異常な状態はstructured DecodeErrorとして返す。Phase 3のzero-stream guardは維持した。
- デコード前にstream-info probeへ`max_pixels`/`max_samples`制約を渡し、decoder contextにも適用する。映像入力上限は各辺8192 pxかつ33,177,600 pixels、音声入力は最大64 channels・131,072 samples/frame、出力allocationは64 MiB以下。RGBA outputは1 frameずつ返し、frame queueは作成していない。
- GUI、UI呼出し、playback worker、seek、CPAL、project I/O、exportは未実装。新しいcrate・外部crate・async runtimeも追加していない。

## 2. 変更ファイル

### 新規

- `crates/snapclip-ffmpeg/src/decoder/mod.rs`
- `crates/snapclip-ffmpeg/src/decoder/video.rs`
- `crates/snapclip-ffmpeg/src/decoder/audio.rs`
- `crates/snapclip-ffmpeg/tests/decode.rs`
- `docs/reports/phase-4-report.md`

### 変更

- `crates/snapclip-ffmpeg/src/error.rs`: structured DecodeError / DecodeErrorKind。
- `crates/snapclip-ffmpeg/src/metadata.rs`: StreamTimestamp、VideoFrame、VideoPixelFormat、AudioChunk、OutputChannelLayout。
- `crates/snapclip-ffmpeg/src/lib.rs`: safe decoder型のre-export。
- `crates/snapclip-ffmpeg/tests/fixtures/generate.sh`: 1920×1080、44.1 kHz stereo、5.1 WAV fixtureを既存generatorへ追加。
- `crates/snapclip-ffmpeg/tests/fixtures/README.md`: 追加fixture説明。
- `docs/performance-budget.md`: Phase 4 API経由の実測値と計測条件。

削除なし。生成mediaはignoredな`target/phase3-fixtures/`内のみ。`Cargo.toml`、`Cargo.lock`、CI、`snapclip-domain`、`snapclip-app`、Phase 0/1/2/3成果物は変更していない。

## 3. 依存関係

このPhaseでcrate依存・native library versionの追加、削除、更新はない。既存の`snapclip-ffmpeg`専用`rsmpeg = "=0.18.0+ffmpeg.8.0"`とFFmpeg 8.0.1を継続使用した。

| 依存 | Phase 4での変更 | 用途 / license / 要件 |
|---|---|---|
| `rsmpeg 0.18.0+ffmpeg.8.0` | なし | 既存FFmpeg FFI wrapper、MIT、upstream MSRV Rust 1.81。workspace toolchainはRust 1.100.1。 |
| `rusty_ffmpeg 0.16.7+ffmpeg.8` | なし | 既存transitive build dependency、MIT。 |
| private FFmpeg 8.0.1 shared libraries | なし | LGPL 2.1 or laterの設定でbuild。詳細・native versionsはPhase 3 build configurationを参照。 |
| system FFmpeg 9.0.3 | product依存ではない | fixture生成CLIのみ。GPL-enabled buildであり、productへ同梱していない。 |

Rust toolchain minimumはworkspaceで固定した1.100.1から変更なし。Windows/macOSを含む最低OS要件はこのPhaseで実測しておらず、変更・適合を主張しない。

`cargo tree -i rsmpeg`では逆依存が`snapclip-ffmpeg`のみ。`cargo tree -p snapclip-domain`は既存serde/serde_jsonのみで、FFmpeg、GUI、CPAL依存なし。Cargoはpinned `rsmpeg` requirementのbuild metadataについて既知warningを表示するが、版を変更せず、strict Clippy gateは通過した。

## 4. テスト

環境はFedora Linux 45 x86_64、rustc/cargo 1.100.1、Clang/libclang 20、private FFmpeg 8.0.1 shared libraries、fixture CLIはsystem FFmpeg 9.0.3。指定された`PATH`、`LIBCLANG_PATH`、`BINDGEN_EXTRA_CLANG_ARGS`、`FFMPEG_PKG_CONFIG_PATH`、`PKG_CONFIG_PATH`、`LD_LIBRARY_PATH`を設定した。

| コマンド / 確認 | 結果 |
|---|---|
| `bash crates/snapclip-ffmpeg/tests/fixtures/generate.sh target/phase3-fixtures` | PASS。既存11カテゴリとPhase 3 edge fixturesに加えて、1920×1080 downscale、44.1 kHz stereo、5.1素材を生成。binaryはtarget内のみ。 |
| `cargo fmt --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS。Cargoのrsmpeg build-metadata warningは既知のまま。 |
| `SNAPCLIP_TEST_FIXTURE_DIR=<absolute target/phase3-fixtures> cargo test --workspace -- --nocapture` | PASS: app 4、domain 10、FFmpeg unit 7、decode integration 8、Probe integration 4、合計33 tests。 |
| `cargo build --workspace` | PASS |
| `cargo doc --workspace --no-deps` | PASS |
| `cargo tree -i rsmpeg` | PASS。依存先は`snapclip-ffmpeg`のみ。 |
| `cargo tree -p snapclip-domain` | PASS。FFmpeg/GUI/CPALなし。 |
| release `measures_full_high_resolution_decode_throughput`を3回、`/usr/bin/time`付きで実行 | PASS。計測結果は§5。 |
| 10回のVideoDecoder open/decode/drop後に`/proc/self/fd`を比較 | PASS。file descriptorの増加なし。 |
| corrupted/truncated/zero-stream/unknown-codec入力 | PASS。structured errorまたはdecode終了。panic、SIGABRT、無限loopなし。 |

未実行: Windows/macOS、glibc 2.28、Core 2 Duo級CPU、古いmacOS、GitHub Actions remote run。すべて未検証のままであり、今回のLinux結果で`PASS`へ変更していない。

## 5. 性能

release integration testで1920×1080、25 fps、25 frames、約1秒、165,669 bytesのH.264 Matroskaを読み、最大1280×720 RGBA8へ縮小した。素材はsystem FFmpeg 9.0.3 / libopenh264で生成。decoder open後から最後のframe返却までを計測し、file open/Probeは区間外。decoderはsoftware decode、FFmpeg default thread settings。

計測条件: Fedora Linux 45 x86_64 / glibc 2.44、Intel Core i7-6600U @ 2.60 GHz（2 cores / 4 logical CPUs）、RAM 11 GiB、Intel HD Graphics 520（decodeでは未使用）、private FFmpeg 8.0.1。

| Run | decoder elapsed | user CPU | system CPU | process elapsed | peak RSS |
|---:|---:|---:|---:|---:|---:|
| 1 | 201 ms | 0.21 s | 0.02 s | 0.25 s | 26,644 KiB |
| 2 | 156 ms | 0.16 s | 0.02 s | 0.19 s | 26,528 KiB |
| 3 | 170 ms | 0.18 s | 0.02 s | 0.21 s | 26,560 KiB |

25 framesのdecoder elapsed中央値は170 ms（このfixtureでは約147 frames/s）。Peak RSSにはRust test harnessとFFmpeg librariesを含み、decoder allocation単体値ではない。Core 2 Duo級CPUへの性能予測には使えない。

- 最大RGBA frameは3,686,400 bytes（3.52 MiB）。frame queueはなく、上位へは1 frameずつ返す。
- AudioChunkは最大100 ms。48 kHz stereo interleaved f32では38,400 bytes。音声output allocationは64 MiB上限。
- Playback queue容量はPhase 4で実装していないためN/A。
- 既存の720p CLI測定と今回のRust API測定は測定対象が異なり、相互に代用しない。

## 6. 問題点

- AAC fixtureは1秒の素材に対して48,128 sample framesを返した。FFmpeg CLIで同じ素材をf32le出力した場合はskip/padding処理により48,000 sample framesだった。Phase 4仕様はdecoder/resamplerの遅延出力flushを要求する一方、gapless trim/skip-samples適用規則を定めていないため、本APIではdecoderが返すpaddingを保持し、勝手にtrimしていない。Phase 5でtimeline durationやskip-samples side dataに基づく扱いを決定する必要がある。
- Audio streamのsample rate / format / channel layoutがdecode中に変化する場合は、現状`InvalidAudioLayout`を返す。再構成や連続再samplingは未対応。
- FFmpegはcorrupt/unknown codec fixtureについてstderrへ診断を出力する。Rust APIはpanicせずstructured errorを返すが、FFmpeg log callbackの統合は行っていない。
- 64-channel / 131,072 input audio sample-frame / 64 MiB output allocation、映像33,177,600 input pixelはPhase 4 safety limits。上限を超えるmediaは明示的に拒否する。
- Windows/macOS native decoder build/load、glibc 2.28、旧CPU、remote CIは未検証。Phase 0/1からの状態を保持する。

## 7. 受け入れ条件

| # | 条件 | 判定 | 根拠 |
|---:|---|---|---|
| 1 | GUIなしで動画frameとPCMを取得できる | **PASS** | decoder integration testsがRust APIのみで全動画frameとPCM chunksを取得。 |
| 2 | デコード処理がUI threadに存在しない | **PASS** | Phase 4ではapp/UIからdecoderを呼ばず、同期APIの呼出し元threadをcaller-ownedとする。worker-thread testでopen/decode/dropをworker内に閉じた。UI integration自体は後続Phase。 |
| 3 | FFmpeg objectの解放を確認する | **PASS** | rsmpeg RAII/drop経路を使用。Linuxで10回のopen/decode/drop後にfile descriptor増加なし。 |

## 8. 次フェーズへの引き継ぎ

- `VideoDecoder`は最大1280×720 RGBA8、upscaleなし、display matrixによる回転適用なし。`StreamTimestamp`はstream time_base付きraw signed PTSを表し、欠損時は`None`。
- `AudioDecoder`はinterleaved f32、source sample rate default、Stereo default、Mono/Stereo指定可。5.1等はStereoへdownmix。1 chunkは最大100 ms。
- Playback側はAPIをUI threadから直接呼ばず、所有workerへdecoderを閉じ込める。Phase 4ではworker pool、bounded playback queue、seek、clock、CPALを作成していない。
- AAC等のskip-samples/paddingのtrim規則を決定し、必要ならduration/PTSと一貫させる。dynamic audio format changeの対応方針も検討する。
- Phase 0の未検証OS/CPU/glibc/CPAL等とPhase 1 remote GitHub Actions未確認は未解決として保持する。Phase 4のLinux測定のみを根拠に他環境の互換性を主張しない。
