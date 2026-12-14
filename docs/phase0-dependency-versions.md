# Phase 0 依存バージョン表

これらは独立した`spikes/phase0/`だけに固定した調査候補であり、製品Workspaceの依存採用ではない。各スパイクの`Cargo.lock`で推移依存を固定している。無計画な一括更新は行っていない。

| Component | Fixed version / configuration | Directness | License | Declared Rust / OS requirement | Phase 0 result |
|---|---|---|---|---|---|
| Rust / Cargo | 1.100.1 / `rust-toolchain.toml` | toolchain | MIT / Apache-2.0 | Fedora 45 x86_64 hostで試験。ほかのtarget未試験。 | Host build PASS |
| eframe | 0.38.0; `default-features = false`, `default_fonts`, `x11` | direct GUI spike | MIT OR Apache-2.0 | crate MSRV 1.95。各OSの最低版はこの試験では確定しない。 | Glow / wgpuをhostでbuild・run |
| eframe Glow renderer | `glow` feature | eframe feature | dependency licenses follow locked crates | Fedora 45 / Intel HD 520で試験 | PASS |
| eframe wgpu renderer | `wgpu` feature | eframe feature | dependency licenses follow locked crates | Fedora 45 / Intel HD 520 Vulkanで試験 | PASS |
| wgpu | 30.0.2 | eframe wgpu transitive dependency | MIT OR Apache-2.0 | crate MSRV 1.87.0 | Vulkan adapterでhost runtime PASS |
| glow | 0.17.0 | eframe Glow transitive dependency | MIT OR Apache-2.0 OR Zlib | crate manifestにRust MSRV宣言なし | OpenGL host runtime PASS |
| rsmpeg | `=0.18.0+ffmpeg.8.0`, `ffmpeg8` default feature | direct FFmpeg spike | MIT | crate MSRV 1.81.0。OS minimumは宣言されていない。 | FFmpeg 8.0.1とClang 20条件でPASS |
| rusty_ffmpeg | 0.16.7+ffmpeg.8 | rsmpeg transitive build integration | MIT | packageに`rust-version`宣言なし。 | bindgen経由のbuild成功 |
| bindgen | 0.71.1 | rusty_ffmpeg build dependency | BSD-3-Clause | libclangが必要。OS最低版はPhase 0で確定していない。 | Clang 20指定PASS。libclang 23で生成bindingの問題を再現。 |
| clang-sys | 1.9.1 | bindgen build dependency | Apache-2.0 | 外部libclangをロード。 | Clang 20でbuild PASS。 |
| FFmpeg C libraries | 8.0.1; shared, non-static; `--disable-gpl --disable-nonfree --disable-autodetect` | external native dependency | GNU LGPL 2.1 or later (実際の`ffmpeg -L`) | Fedora成果物はglibc 2.28で動かない。配布用はglibc 2.28基準内でbuildする方針。 | Fedora hostでbuild・load PASS。UBI8でFedora成果物はKNOWN ISSUE。 |
| CPAL candidate A | 0.17.3 | direct optional audio spike dependency | Apache-2.0 | Manifest MSRV 1.78。READMEのbackend MSRVはCoreAudio 1.80、ALSA 1.82。macOS最低版は明記なし。 | Linux ALSA build・device列挙PASS。macOS 12未試験。 |
| CPAL candidate B | 0.18.2 | direct optional audio spike dependency | Apache-2.0 | MSRV 1.85。READMEのCoreAudio最低版はmacOS 14.2。 | Linux ALSA build・device列挙PASS。macOS 12目標と衝突。 |
| ALSA | alsa-lib-devel / alsa-lib 1.2.16.1-2.fc45 | Fedora native build/runtime package | package license not audited in this spike | Fedora 45 host。 | CPAL両候補のbuild・列挙に使用。 |
| system FFmpeg CLI | ffmpeg-free 9.0.3-1.fc45 | host export-CLI test only | GPL-enabled Fedora build | Fedora 45 host。 | Version/encoder probe対象。Preview librariesには使用しない。 |
| Rust CLI probe | no third-party crate | isolated behavior spike | project code | Rust 1.100.1 host | Missing CLI/version/encoder cases tested. |

## 推移依存・feature精査

| Spike / feature set | `cargo tree` normal-edge unique nodes (root含む) | Cargo.lock package entries |
|---|---:|---:|
| rsmpeg / FFmpeg 8 | — | 44 |
| eframe / Glow | 133 | 293 |
| eframe / wgpu | 174 | 293 |
| CPAL 0.17.3 + 0.18.2 candidate-both | — | 104 |
| CLI probe | — | 1 |

eframeの292 locked dependency entriesはGlow/wgpu双方の候補を含むlockfile数であり、各rendererが同時にcompileされる意味ではない。選択featureごとの通常依存node数はGlow 133、wgpu 174。UI spikeではeframeのdefault feature群を無効化し、Glowまたはwgpuを個別に有効化した。CPAL treeは`alsa 0.11.0`、`alsa-sys 0.4.0`、`dasp_sample 0.11.0`等。3つのCargo spike treeで`tokio`/`async-std`は確認されず、CLI probeには第三者crateがない。

## 変更・採用範囲

- 製品用Cargo workspace/manifestは作成していない。
- crate追加・削除・既存crate更新はない。version pinはPhase 0スパイク用。
- `rsmpeg`のCargo requirementはspecどおり`=0.18.0+ffmpeg.8.0`。Cargoがsemver build metadataをversion比較に使わない旨のwarningを出すが、Cargo.lockで取得したパッケージ版を固定している。
- `rusty_ffmpeg`には`FFMPEG_PKG_CONFIG_PATH=<FFmpeg prefix>/lib/pkgconfig`が必要。Clang 20を`LIBCLANG_PATH`で指定し、resource includeを`BINDGEN_EXTRA_CLANG_ARGS`で指定する。
- Rustの推移依存ライセンス全件監査、FFmpegソース/NOTICE同梱確認、法務レビューは未完了。配布前の人間による確認が必要。
