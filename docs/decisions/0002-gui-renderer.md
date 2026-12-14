# ADR 0002: eframe renderer candidate

- Status: Glow selected as the lightweight-first candidate; minimum-GPU and cross-OS validation remain open.
- Candidate: eframe 0.38.0.

## Context and method

The same isolated empty eframe app was built in release mode with Rust 1.100.1. `default-features = false`, `default_fonts`, and `x11` were shared; only the renderer feature changed. No product UI or timeline code was added. The window closes itself after eight seconds. `first_frame_ms` measures from the app-creation closure to its first UI callback, not full process cold start.

| Measurement | Glow | wgpu |
|---|---:|---:|
| Binary bytes | 9,823,768 | 17,070,936 |
| First UI callback | 1 ms | 1 ms |
| Peak RSS | 68,936 KiB | 76,672 KiB |
| Unique normal-edge Cargo tree nodes, including root | 133 | 174 |
| Runtime | PASS on Intel HD Graphics 520 | PASS on Intel HD Graphics 520 |

Host: Fedora 45 x86_64, Intel Core i7-6600U, Intel HD Graphics 520, Mesa 26.2.8. Glow used the OpenGL/X11 path. wgpu reported `Intel(R) HD Graphics 520 (SKL GT2)`, backend `Vulkan`, device type `IntegratedGpu`. The session was Wayland with `DISPLAY=:0`; the smoke binary explicitly enabled X11, so this is an XWayland test, not native Wayland validation.

## Decision

Keep Glow as the first renderer candidate because it produced a smaller binary and fewer resolved normal dependencies in this minimal build. Both backends launched successfully on the tested GPU, so the data does not establish a minimum-GPU winner. Keep wgpu as a measured alternative until the required older-GPU matrix is run.

## Consequences and follow-up

- The measured Glow binary was 7,247,168 bytes smaller and peak RSS was 7,736 KiB lower in this empty-app test.
- The 1 ms first-callback values are not comparable cold-start measurements; no representative editing workload or frame-rate benchmark was run.
- Do not infer support for second-generation Intel integrated graphics, Core 2 Duo-era systems, Windows, macOS, or native Wayland.
- Re-run `bash spikes/phase0/scripts/run-gui-smokes.sh` on the target GPU/OS matrix before fixing the product renderer.
