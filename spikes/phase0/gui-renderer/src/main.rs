#[cfg(all(feature = "renderer-glow", feature = "renderer-wgpu"))]
compile_error!("select one renderer feature at a time");

#[cfg(not(any(feature = "renderer-glow", feature = "renderer-wgpu")))]
compile_error!("select renderer-glow or renderer-wgpu");

use std::time::{Duration, Instant};

struct SmokeApp {
    started_at: Instant,
    startup_reported: bool,
}

impl eframe::App for SmokeApp {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        if !self.startup_reported {
            eprintln!("first_frame_ms={}", self.started_at.elapsed().as_millis());
            self.startup_reported = true;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        if self.started_at.elapsed() >= Duration::from_secs(8) {
            ui.ctx()
                .send_viewport_cmd(eframe::egui::ViewportCommand::Close);
        }
        ui.label("Phase 0 renderer smoke test");
    }
}

#[cfg(feature = "renderer-glow")]
const RENDERER: eframe::Renderer = eframe::Renderer::Glow;

#[cfg(feature = "renderer-wgpu")]
const RENDERER: eframe::Renderer = eframe::Renderer::Wgpu;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        renderer: RENDERER,
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([480.0, 240.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Phase 0 renderer smoke",
        options,
        Box::new(|_creation_context| {
            #[cfg(feature = "renderer-wgpu")]
            if let Some(render_state) = _creation_context.wgpu_render_state.as_ref() {
                let info = render_state.adapter.get_info();
                eprintln!(
                    "wgpu_adapter={} backend={:?} device_type={:?}",
                    info.name, info.backend, info.device_type
                );
            }
            Ok(Box::new(SmokeApp {
                started_at: Instant::now(),
                startup_reported: false,
            }))
        }),
    )
}
