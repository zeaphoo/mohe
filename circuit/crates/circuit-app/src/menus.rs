//! Top menu bar: File / Edit / Draw / Options / Circuits + Run control.

use crate::app::{CircuitApp, NewKind};
use crate::examples::ExampleNode;

pub fn top_bar(ctx: &egui::Context, app: &mut CircuitApp) {
    egui::TopBottomPanel::top("menubar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.menu_button(app.locale.tr("File"), |ui| file_menu(ctx, ui, app));
            ui.menu_button(app.locale.tr("Edit"), |ui| edit_menu(ctx, ui, app));
            ui.menu_button(app.locale.tr("Draw"), |ui| draw_menu(ui, app));
            ui.menu_button(app.locale.tr("Options"), |ui| options_menu(ui, app));
            ui.menu_button(app.locale.tr("Circuits"), |ui| examples_menu(ui, app));
        });
    });
}

// Java verticalPanel on the right side: Reset + RUN/Stop, then the
// Simulation Speed / Current Speed / Power Brightness scrollbars
pub fn control_panel(ctx: &egui::Context, app: &mut CircuitApp) {
    egui::SidePanel::right("run_controls")
        .exact_width(166.0)
        .resizable(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button(app.locale.tr("Reset")).clicked() {
                    app.reset_action();
                }
                let running = app.sim.sim_running;
                if ui
                    .button(app.locale.tr(if running { "Stop" } else { "Run" }))
                    .clicked()
                {
                    if running {
                        app.sim.sim_running = false;
                    } else {
                        app.sim.sim_running = true;
                        app.sim.last_iter_time = 0;
                        app.sim.cx.stop_message = None;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(app.locale.tr("Simulation Speed"));
            ui.add(egui::Slider::new(&mut app.sim.speed_bar, 0..=260));
            ui.add_space(6.0);
            ui.label(app.locale.tr("Current Speed"));
            ui.add(egui::Slider::new(&mut app.sim.current_bar, 1..=100));
            ui.add_space(6.0);
            ui.label(app.locale.tr("Power Brightness"));
            ui.add(egui::Slider::new(&mut app.sim.power_bar, 1..=100));
        });
}

fn file_menu(ctx: &egui::Context, ui: &mut egui::Ui, app: &mut CircuitApp) {
    if ui.button(app.locale.tr("New (blank)")).clicked() {
        app.new_circuit();
        ui.close();
    }
    if ui.button(app.locale.tr("Open File...")).clicked() {
        app.dialog = Some(crate::text_dialogs::DialogState::OpenFile(String::new()));
        ui.close();
    }
    if ui.button(app.locale.tr("Save File...")).clicked() {
        app.dialog = Some(crate::text_dialogs::DialogState::SaveFile(String::new()));
        ui.close();
    }
    if ui.button(app.locale.tr("Import from Text...")).clicked() {
        app.dialog = Some(crate::text_dialogs::DialogState::ImportText(String::new()));
        ui.close();
    }
    if ui.button(app.locale.tr("Export as Text...")).clicked() {
        let s = app.dump_full();
        app.dialog = Some(crate::text_dialogs::DialogState::ExportText(s));
        ui.close();
    }
    if ui.button(app.locale.tr("Export as URL...")).clicked() {
        let s = app.dump_full();
        let enc = circuit_core::lzstring::compress_to_encoded_uri_component(&s);
        app.dialog = Some(crate::text_dialogs::DialogState::ExportUrl(format!(
            "https://www.falstad.com/circuit/circuitjs.html?ctz={}",
            enc
        )));
        ui.close();
    }
    if ui.button(app.locale.tr("Export to Clipboard")).clicked() {
        let s = app.dump_full();
        ctx.copy_text(s);
        app.status = app.locale.tr("circuit exported to clipboard");
        ui.close();
    }
    if ui.button(app.locale.tr("Reset View")).clicked() {
        app.zoom = 1.0;
        app.pan = [40.0, 40.0];
        ui.close();
    }
}

fn edit_menu(ctx: &egui::Context, ui: &mut egui::Ui, app: &mut CircuitApp) {
    ui.add_enabled_ui(app.undo.can_undo(), |ui| {
        if ui.button(app.locale.tr("Undo  (Ctrl+Z)")).clicked() {
            app.do_undo();
            ui.close();
        }
    });
    ui.add_enabled_ui(app.undo.can_redo(), |ui| {
        if ui.button(app.locale.tr("Redo  (Ctrl+Y)")).clicked() {
            app.do_redo();
            ui.close();
        }
    });
    ui.separator();
    let has_sel = !app.selection.is_empty();
    ui.add_enabled_ui(has_sel, |ui| {
        if ui.button(app.locale.tr("Copy  (Ctrl+C)")).clicked() {
            let s = app.dump_selection();
            if !s.is_empty() {
                ctx.copy_text(s);
            }
            ui.close();
        }
        if ui.button(app.locale.tr("Cut  (Ctrl+X)")).clicked() {
            let s = app.dump_selection();
            if !s.is_empty() {
                ctx.copy_text(s);
                app.do_delete();
            }
            ui.close();
        }
        if ui.button(app.locale.tr("Delete  (Del)")).clicked() {
            app.do_delete();
            ui.close();
        }
    });
    if ui.button(app.locale.tr("Select All  (Ctrl+A)")).clicked() {
        app.select_all();
        ui.close();
    }
    ui.label(app.locale.tr("Paste: Ctrl+V"));
}

fn add_item(ui: &mut egui::Ui, app: &mut CircuitApp, k: NewKind) {
    let label = app.locale.tr(k.label());
    if ui.selectable_label(app.pending_kind == Some(k), label).clicked() {
        app.start_add(k);
        ui.close();
    }
}

fn draw_menu(ui: &mut egui::Ui, app: &mut CircuitApp) {
    ui.menu_button(app.locale.tr("Basics"), |ui| {
        add_item(ui, app, NewKind::Wire);
        add_item(ui, app, NewKind::Resistor);
        add_item(ui, app, NewKind::Capacitor);
        add_item(ui, app, NewKind::PolarCapacitor);
        add_item(ui, app, NewKind::Inductor);
        add_item(ui, app, NewKind::Switch);
        add_item(ui, app, NewKind::Switch2);
        add_item(ui, app, NewKind::PushSwitch);
        add_item(ui, app, NewKind::MbbSwitch);
        add_item(ui, app, NewKind::Ground);
    });
    ui.menu_button(app.locale.tr("Inputs and Outputs"), |ui| {
        add_item(ui, app, NewKind::VoltageDc);
        add_item(ui, app, NewKind::VoltageAc);
        add_item(ui, app, NewKind::Clock);
        add_item(ui, app, NewKind::Current);
        add_item(ui, app, NewKind::Rail);
        add_item(ui, app, NewKind::VarRail);
        add_item(ui, app, NewKind::Sweep);
        add_item(ui, app, NewKind::Noise);
        add_item(ui, app, NewKind::Antenna);
        add_item(ui, app, NewKind::Am);
        add_item(ui, app, NewKind::Fm);
        add_item(ui, app, NewKind::AudioInput);
        add_item(ui, app, NewKind::LogicInput);
        add_item(ui, app, NewKind::LabeledNode);
        add_item(ui, app, NewKind::Output);
        add_item(ui, app, NewKind::LogicOutput);
        add_item(ui, app, NewKind::Probe);
        add_item(ui, app, NewKind::TestPoint);
        add_item(ui, app, NewKind::ScopeElm);
        add_item(ui, app, NewKind::StopTrigger);
        add_item(ui, app, NewKind::DataRecorder);
        add_item(ui, app, NewKind::AudioOutput);
    });
    ui.menu_button(app.locale.tr("Active Components"), |ui| {
        add_item(ui, app, NewKind::Diode);
        add_item(ui, app, NewKind::Led);
        add_item(ui, app, NewKind::Zener);
        add_item(ui, app, NewKind::TunnelDiode);
        add_item(ui, app, NewKind::Varactor);
        add_item(ui, app, NewKind::Diac);
        add_item(ui, app, NewKind::Npn);
        add_item(ui, app, NewKind::Pnp);
        add_item(ui, app, NewKind::NpnDarlington);
        add_item(ui, app, NewKind::PnpDarlington);
        add_item(ui, app, NewKind::NMosfet);
        add_item(ui, app, NewKind::PMosfet);
        add_item(ui, app, NewKind::NJfet);
        add_item(ui, app, NewKind::PJfet);
        add_item(ui, app, NewKind::Scr);
        add_item(ui, app, NewKind::Triac);
        add_item(ui, app, NewKind::Triode);
        add_item(ui, app, NewKind::OpAmp);
        add_item(ui, app, NewKind::OpAmpReal);
        add_item(ui, app, NewKind::Comparator);
        add_item(ui, app, NewKind::Ota);
        add_item(ui, app, NewKind::Optocoupler);
    });
    ui.menu_button(app.locale.tr("Other Passive Components"), |ui| {
        add_item(ui, app, NewKind::Fuse);
        add_item(ui, app, NewKind::Lamp);
        add_item(ui, app, NewKind::Pot);
        add_item(ui, app, NewKind::Thermistor);
        add_item(ui, app, NewKind::Ldr);
        add_item(ui, app, NewKind::SparkGap);
        add_item(ui, app, NewKind::Memristor);
        add_item(ui, app, NewKind::Crystal);
        add_item(ui, app, NewKind::TransLine);
        add_item(ui, app, NewKind::Transformer);
        add_item(ui, app, NewKind::TappedTransformer);
        add_item(ui, app, NewKind::CustomTransformer);
        add_item(ui, app, NewKind::Relay);
        add_item(ui, app, NewKind::TimeDelayRelay);
        add_item(ui, app, NewKind::DcMotor);
        add_item(ui, app, NewKind::LedArray);
    });
    ui.menu_button(app.locale.tr("Logic Gates"), |ui| {
        add_item(ui, app, NewKind::And);
        add_item(ui, app, NewKind::Nand);
        add_item(ui, app, NewKind::Or);
        add_item(ui, app, NewKind::Nor);
        add_item(ui, app, NewKind::Xor);
        add_item(ui, app, NewKind::Inverter);
        add_item(ui, app, NewKind::Schmitt);
        add_item(ui, app, NewKind::InvertingSchmitt);
        add_item(ui, app, NewKind::AnalogSwitch);
        add_item(ui, app, NewKind::AnalogSwitch2);
    });
    ui.menu_button(app.locale.tr("Digital Chips"), |ui| {
        add_item(ui, app, NewKind::DFlipFlop);
        add_item(ui, app, NewKind::JkFlipFlop);
        add_item(ui, app, NewKind::TFlipFlop);
        add_item(ui, app, NewKind::Latch);
        add_item(ui, app, NewKind::Counter);
        add_item(ui, app, NewKind::RingCounter);
        add_item(ui, app, NewKind::Monostable);
        add_item(ui, app, NewKind::Timer);
        add_item(ui, app, NewKind::Vco);
        add_item(ui, app, NewKind::PhaseComp);
        add_item(ui, app, NewKind::Mux);
        add_item(ui, app, NewKind::Demux);
        add_item(ui, app, NewKind::PisoShift);
        add_item(ui, app, NewKind::SipoShift);
        add_item(ui, app, NewKind::SeqGen);
        add_item(ui, app, NewKind::HalfAdder);
        add_item(ui, app, NewKind::FullAdder);
        add_item(ui, app, NewKind::TriState);
        add_item(ui, app, NewKind::Sram);
        add_item(ui, app, NewKind::Adc);
        add_item(ui, app, NewKind::Dac);
        add_item(ui, app, NewKind::SevenSegDecoder);
        add_item(ui, app, NewKind::SevenSeg);
        add_item(ui, app, NewKind::CustomLogic);
    });
    ui.menu_button(app.locale.tr("Active Building Blocks"), |ui| {
        add_item(ui, app, NewKind::Vcvs);
        add_item(ui, app, NewKind::Vccs);
        add_item(ui, app, NewKind::Ccvs);
        add_item(ui, app, NewKind::Cccs);
        add_item(ui, app, NewKind::Cc2);
        add_item(ui, app, NewKind::Cc2Neg);
    });
    ui.menu_button(app.locale.tr("Graphics and Other"), |ui| {
        add_item(ui, app, NewKind::Text);
        add_item(ui, app, NewKind::Box);
        add_item(ui, app, NewKind::CustomComposite);
    });
}

fn options_menu(ui: &mut egui::Ui, app: &mut CircuitApp) {
    if ui
        .checkbox(&mut app.sim.sim_running, app.locale.tr("Simulation Running"))
        .changed()
        && app.sim.sim_running
    {
        app.sim.last_iter_time = 0;
    }
    ui.separator();
    ui.checkbox(&mut app.sim.show_volts, app.locale.tr("Show Voltage"));
    ui.checkbox(&mut app.sim.show_values, app.locale.tr("Show Values"));
    ui.checkbox(&mut app.sim.show_dots, app.locale.tr("Show Current"));
    ui.checkbox(&mut app.sim.show_power, app.locale.tr("Show Power"));
    ui.checkbox(&mut app.convention, app.locale.tr("Conventional Current"));
    ui.separator();
    ui.checkbox(&mut app.euro_resistor, app.locale.tr("European Resistors"));
    ui.checkbox(&mut app.euro_gate, app.locale.tr("European Gates"));
    ui.checkbox(&mut app.printable, app.locale.tr("White Background"));
    ui.checkbox(&mut app.sim.small_grid, app.locale.tr("Small Grid"));
    ui.checkbox(&mut app.sim.cx.adjust_time_step, app.locale.tr("Adjust Timestep"));
    ui.separator();
    // Java Options menu has a Language submenu of radio items; a nested
    // ComboBox here swallowed clicks, so use the same submenu pattern.
    ui.menu_button(app.locale.tr("Language"), |ui| {
        if ui.radio(app.locale_name == "en", "English").clicked()
            && app.locale_name != "en"
        {
            app.locale_name = "en".to_string();
            app.locale = crate::locale::Locale::english();
        }
        if ui.radio(app.locale_name == "zh", "中文").clicked()
            && app.locale_name != "zh"
        {
            app.locale_name = "zh".to_string();
            app.locale = crate::locale::Locale::load("zh");
        }
    });
}

fn examples_menu(ui: &mut egui::Ui, app: &mut CircuitApp) {
    // folders recurse via nested menu buttons
    fn walk(ui: &mut egui::Ui, nodes: &[ExampleNode]) -> Option<String> {
        let mut chosen: Option<String> = None;
        for n in nodes {
            match n {
                ExampleNode::Folder { name, children } => {
                    ui.menu_button(name.as_str(), |ui| {
                        if let Some(f) = walk(ui, children) {
                            chosen = Some(f);
                        }
                    });
                }
                ExampleNode::Circuit { name, file, .. } => {
                    if ui.button(name.as_str()).clicked() {
                        chosen = Some(file.clone());
                    }
                }
            }
        }
        chosen
    }
    let root = std::mem::take(&mut app.examples.root);
    let chosen = walk(ui, &root);
    app.examples.root = root;
    if let Some(file) = chosen {
        if let Some(text) = app.examples.read_circuit(&file) {
            app.load_text(&text);
        }
        ui.close();
    }
}
