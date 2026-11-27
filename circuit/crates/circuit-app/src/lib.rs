//! circuit-app: egui/eframe frontend for the CircuitJS port.
//!
//! Two entry points share this library:
//! - native desktop: the `circuit-app` binary (`main.rs`, `eframe::run_native`)
//! - browser: `wasm::start_app` / `wasm::stop_app` (wasm32 builds only)

pub mod app;
pub mod backend;
pub mod edit_dialog;
pub mod examples;
pub mod font;
pub mod locale;
pub mod menus;
pub mod scopes;
pub mod text_dialogs;
pub mod undo;

#[cfg(target_arch = "wasm32")]
pub mod wasm;
