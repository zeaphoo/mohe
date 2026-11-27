//! Plain-text import/export dialogs: ports of ImportFromTextDialog,
//! ExportAsTextDialog, ExportAsLocalFileDialog and the file-open/save
//! part of CirSim's file handling.
//!
//! On wasm there is no filesystem, so "Open File" opens the browser's file
//! picker and "Save File" triggers a browser download (see `web_io`).

use crate::app::CircuitApp;

pub enum DialogState {
    ImportText(String),
    ExportText(String),
    OpenFile(String),
    SaveFile(String),
    ExportUrl(String),
}

pub fn show(ctx: &egui::Context, app: &mut CircuitApp) {
    let Some(state) = app.dialog.take() else {
        return;
    };
    // On wasm the path-based Open/Save dialogs are replaced by the browser's
    // native file picker / download; the picked text lands in a queue that
    // `pump_pending_imports` drains from the frame loop.
    #[cfg(target_arch = "wasm32")]
    match &state {
        DialogState::OpenFile(_) => {
            web_io::open_file_web();
            return;
        }
        DialogState::SaveFile(_) => {
            web_io::save_file_web(app.dump_full());
            return;
        }
        _ => {}
    }
    let mut next: Option<DialogState> = None;
    match state {
        DialogState::ImportText(mut buf) => {
            let mut close = false;
            let mut load = false;
            egui::Window::new("Import from Text")
                .default_size([520.0, 320.0])
                .show(ctx, |ui| {
                    ui.label("Paste circuit text below:");
                    ui.add(
                        egui::TextEdit::multiline(&mut buf)
                            .code_editor()
                            .desired_rows(14)
                            .desired_width(f32::INFINITY),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Import").clicked() {
                            load = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if load {
                let text = buf.clone();
                app.load_text(&text);
            } else if !close {
                next = Some(DialogState::ImportText(buf));
            }
        }
        DialogState::ExportText(text) => {
            let mut close = false;
            egui::Window::new("Export as Text")
                .default_size([520.0, 320.0])
                .show(ctx, |ui| {
                    let mut t = text.as_str();
                    ui.add(
                        egui::TextEdit::multiline(&mut t)
                            .code_editor()
                            .desired_rows(14)
                            .desired_width(f32::INFINITY),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Copy to Clipboard").clicked() {
                            ctx.copy_text(text.clone());
                            app.status = "circuit exported to clipboard".into();
                        }
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    });
                });
            if !close {
                next = Some(DialogState::ExportText(text));
            }
        }
        DialogState::OpenFile(mut path) => {
            let mut close = false;
            let mut open = false;
            egui::Window::new("Open File")
                .default_size([420.0, 90.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Path:");
                        ui.add(
                            egui::TextEdit::singleline(&mut path).desired_width(320.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Open").clicked() {
                            open = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if open {
                match std::fs::read_to_string(path.trim()) {
                    Ok(text) => app.load_text(&text),
                    Err(e) => app.status = format!("open failed: {e}"),
                }
            } else if !close {
                next = Some(DialogState::OpenFile(path));
            }
        }
        DialogState::SaveFile(mut path) => {
            let mut close = false;
            let mut save = false;
            egui::Window::new("Save File")
                .default_size([420.0, 90.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Path:");
                        ui.add(
                            egui::TextEdit::singleline(&mut path).desired_width(320.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            save = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if save {
                let text = app.dump_full();
                match std::fs::write(path.trim(), text) {
                    Ok(()) => app.status = "circuit saved".into(),
                    Err(e) => app.status = format!("save failed: {e}"),
                }
            } else if !close {
                next = Some(DialogState::SaveFile(path));
            }
        }
        DialogState::ExportUrl(url) => {
            let mut close = false;
            egui::Window::new("Export as URL")
                .default_size([520.0, 140.0])
                .show(ctx, |ui| {
                    ui.label("URL for this circuit is:");
                    let mut t = url.as_str();
                    ui.add(
                        egui::TextEdit::multiline(&mut t)
                            .code_editor()
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                    if url.len() > 2000 {
                        ui.label(
                            "Warning: this URL is longer than 2000 characters \
                             and may not work in some browsers.",
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Copy to Clipboard").clicked() {
                            ctx.copy_text(url.clone());
                        }
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    });
                });
            if !close {
                next = Some(DialogState::ExportUrl(url));
            }
        }
    }
    app.dialog = next;
}

/// Drain any circuit texts picked via the browser file dialog and load them
/// into the app. Called once per frame; a no-op on native (empty queue).
pub fn pump_pending_imports(_app: &mut CircuitApp) {
    #[cfg(target_arch = "wasm32")]
    web_io::pump(_app);
}

/// Browser-only file open/save. Native builds never compile this module.
#[cfg(target_arch = "wasm32")]
mod web_io {
    use super::*;
    use std::sync::Mutex;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::{Blob, FileReader, HtmlAnchorElement, HtmlInputElement, Url};

    /// Circuit texts picked from the browser file picker, waiting to be
    /// loaded by `pump` on the next frame.
    static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());

    pub fn pump(app: &mut CircuitApp) {
        let pending: Vec<String> = std::mem::take(&mut *PENDING.lock().unwrap());
        for text in pending {
            app.load_text(&text);
        }
    }

    /// Open the browser file picker; the chosen file's text is queued and
    /// loaded on the next frame. One-shot handlers are intentionally leaked
    /// (standard web-sys pattern for one-shot DOM callbacks).
    pub fn open_file_web() {
        let document = web_sys::window().unwrap().document().unwrap();
        let input: HtmlInputElement = document
            .create_element("input")
            .unwrap()
            .dyn_into()
            .expect("input element");
        input.set_type("file");
        input.set_accept(".txt,text/plain");

        let onchange = {
            let input = input.clone();
            Closure::once(move || {
                if let Some(files) = input.files() {
                    if let Some(file) = files.get(0) {
                        let reader = FileReader::new().expect("FileReader");
                        let reader2 = reader.clone();
                        let onload = Closure::once(move || {
                            if let Ok(Some(text)) = reader2.result().map(|v| v.as_string()) {
                                PENDING.lock().unwrap().push(text);
                            }
                        });
                        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
                        onload.forget();
                        let _ = reader.read_as_text(&file);
                    }
                }
            })
        };
        input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
        onchange.forget();
        let _ = input.click();
    }

    /// Save the circuit text as a `circuit.txt` browser download.
    pub fn save_file_web(text: String) {
        let window = web_sys::window().unwrap();
        let document = window.document().unwrap();

        let bytes = text.into_bytes();
        let array = js_sys::Uint8Array::from(&bytes[..]);
        let blob = Blob::new_with_u8_array_sequence(&array.into()).expect("Blob");
        let url = Url::create_object_url_with_blob(&blob).expect("object URL");

        let anchor: HtmlAnchorElement = document
            .create_element("a")
            .unwrap()
            .dyn_into()
            .expect("anchor element");
        anchor.set_href(&url);
        anchor.set_download("circuit.txt");
        if let Some(body) = document.body() {
            let _ = body.append_child(anchor.as_ref());
            let _ = anchor.click();
            let _ = body.remove_child(anchor.as_ref());
        }

        // revoke the object URL once the download has started
        let ontimeout = Closure::once(move || {
            let _ = Url::revoke_object_url(&url);
        });
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            ontimeout.as_ref().unchecked_ref(),
            1500,
        );
        ontimeout.forget();
    }
}
