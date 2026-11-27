//! WebAssembly entry point: runs the CircuitJS app inside a browser `<canvas>`.
//!
//! The JS/React host renders a `<canvas id="...">`, then calls `start_app`
//! (exported below) to boot the egui/eframe web runner on that canvas.
//! `stop_app` tears the runner down so the component can be unmounted and
//! remounted (navigation away/back, StrictMode double-mount, ...).
//!
//! Only compiled for `wasm32-unknown-unknown`; the native entry stays in
//! `main.rs` (`eframe::run_native`).

use std::cell::RefCell;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

thread_local! {
    /// The single eframe web runner. `WebRunner::start` begins by calling
    /// `destroy()`, so restarting on the same runner is safe. The runner is
    /// taken out of the slot while `start`'s future runs (its future borrows
    /// `&self`, which must not outlive the thread-local borrow), then put
    /// back once boot completes.
    static RUNNER: RefCell<Option<eframe::WebRunner>> = RefCell::new(None);
}

/// Boot the circuit app on the canvas with the given id. Resolves once the
/// runner is up; the returned promise rejects if the canvas is missing.
#[wasm_bindgen]
pub async fn start_app(canvas_id: &str) -> Result<(), JsValue> {
    let canvas = get_canvas(canvas_id)?;

    let web_options = eframe::WebOptions::default();
    let app_creator = Box::new(|cc: &eframe::CreationContext<'_>| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        crate::font::install_fonts(&cc.egui_ctx);
        Ok(Box::new(crate::app::CircuitApp::new()) as Box<dyn eframe::App>)
    });

    // Take the runner out of the thread-local so the future returned by
    // `start` (which borrows `&self`) does not borrow the thread-local slot.
    let mut runner = RUNNER.with(|r| r.borrow_mut().take());
    let result = {
        let runner = runner.get_or_insert_with(eframe::WebRunner::new);
        runner.start(canvas, web_options, app_creator).await
    };
    // Put the runner back (even on error) so `stop_app` / restarts work.
    RUNNER.with(|r| *r.borrow_mut() = runner);
    result
}

/// Stop the running app and release its canvas event handlers.
#[wasm_bindgen]
pub fn stop_app() {
    RUNNER.with(|r| {
        if let Some(runner) = r.borrow_mut().as_mut() {
            runner.destroy();
        }
    });
}

fn get_canvas(canvas_id: &str) -> Result<web_sys::HtmlCanvasElement, JsValue> {
    let window = web_sys::window().ok_or_else(|| js_str("no window"))?;
    let document = window.document().ok_or_else(|| js_str("no document"))?;
    let element = document
        .get_element_by_id(canvas_id)
        .ok_or_else(|| js_str(&format!("canvas #{canvas_id} not found")))?;
    element
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| js_str("element is not a <canvas>"))
}

fn js_str(s: &str) -> JsValue {
    JsValue::from_str(s)
}
