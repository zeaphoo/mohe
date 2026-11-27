//! circuit-app binary: launches the egui/eframe frontend (native only).
//! The browser entry point lives in `lib.rs` (`wasm::start_app`).

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1150.0, 760.0])
            .with_title("CircuitJS (Rust)"),
        ..Default::default()
    };
    eframe::run_native(
        "CircuitJS (Rust)",
        opts,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            // embedded CJK font (works identically on desktop and wasm)
            circuit_app::font::install_fonts(&cc.egui_ctx);
            Ok(Box::new(circuit_app::app::CircuitApp::new()))
        }),
    )
}
