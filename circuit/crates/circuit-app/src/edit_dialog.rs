//! Element edit dialog: renders `get_edit_info` fields (Java EditDialog).

use circuit_core::elm::{EditKind, EditValue};
use circuit_core::sim::Simulator;
use circuit_core::unitfmt::parse_units;

pub struct EditState {
    pub elm: usize,
    pub texts: Vec<String>,
    pub checks: Vec<bool>,
    pub choices: Vec<usize>,
}

pub fn open(sim: &Simulator, elm: usize) -> EditState {
    let mut texts = Vec::new();
    let mut checks = Vec::new();
    let mut choices = Vec::new();
    let mut n = 0;
    while let Some(info) = sim.elms[elm].get_edit_info(n) {
        match &info.kind {
            EditKind::Value(v) => texts.push(format!("{}", v)),
            EditKind::Text(s) => texts.push(s.clone()),
            EditKind::Checkbox(b) => checks.push(*b),
            EditKind::Choice { selected, .. } => choices.push(*selected),
            _ => {}
        }
        n += 1;
    }
    EditState {
        elm,
        texts,
        checks,
        choices,
    }
}

// returns false when the window was closed
pub fn show(ctx: &egui::Context, state: &mut EditState, sim: &mut Simulator) -> bool {
    if state.elm >= sim.elms.len() {
        return false;
    }
    let mut open = true;
    // Java EditDialog title is a generic "Edit Component"; the element's
    // name (first get_info line) is shown inside as the header
    let title = "Edit Component";
    egui::Window::new(title)
        .open(&mut open)
        .resizable(true)
        .default_width(280.0)
        .show(ctx, |ui| {
            run_fields(ui, state, sim);
        });
    open
}

fn run_fields(ui: &mut egui::Ui, state: &mut EditState, sim: &mut Simulator) {
    let mut rebuild = false;
    {
        let elm = &mut sim.elms[state.elm];

        let mut info_lines = Vec::new();
        elm.get_info(&mut info_lines);
        for l in info_lines {
            ui.label(l);
        }
        ui.separator();

        let mut ti = 0usize;
        let mut ci = 0usize;
        let mut chi = 0usize;
        let mut n = 0usize;
        while let Some(info) = elm.get_edit_info(n) {
            match info.kind {
                EditKind::Value(_) => {
                    let buf = &mut state.texts[ti];
                    ti += 1;
                    let resp = ui
                        .horizontal(|ui| {
                            ui.label(&info.name);
                            ui.text_edit_singleline(buf)
                        })
                        .inner;
                    if resp.lost_focus() {
                        if let Ok(v) = parse_units(buf.trim()) {
                            rebuild = elm.set_edit_value(n, &EditValue::Num(v)) || rebuild;
                            *buf = format!("{}", v);
                        }
                    }
                }
                EditKind::Text(_) => {
                    let buf = &mut state.texts[ti];
                    ti += 1;
                    let resp = ui
                        .horizontal(|ui| {
                            ui.label(&info.name);
                            ui.text_edit_singleline(buf)
                        })
                        .inner;
                    if resp.lost_focus() {
                        rebuild =
                            elm.set_edit_value(n, &EditValue::Text(buf.clone())) || rebuild;
                    }
                }
                EditKind::Checkbox(_) => {
                    let b = &mut state.checks[ci];
                    ci += 1;
                    if ui.checkbox(b, &info.name).changed() {
                        rebuild = elm.set_edit_value(n, &EditValue::Bool(*b)) || rebuild;
                    }
                }
                EditKind::Choice { ref options, .. } => {
                    let sel = &mut state.choices[chi];
                    chi += 1;
                    let opts = options.clone();
                    ui.horizontal(|ui| {
                        ui.label(&info.name);
                        egui::ComboBox::from_id_salt(format!("edit_choice_{n}"))
                            .selected_text(opts[*sel].as_str())
                            .show_ui(ui, |ui| {
                                for (i, o) in opts.iter().enumerate() {
                                    if ui.selectable_value(sel, i, o).clicked() {
                                        rebuild = elm.set_edit_value(n, &EditValue::Choice(i))
                                            || rebuild;
                                    }
                                }
                            });
                    });
                }
                EditKind::Button => {
                    if ui.button(&info.name).clicked() {
                        rebuild = elm.set_edit_value(n, &EditValue::Button) || rebuild;
                    }
                }
                EditKind::Info(s) => {
                    ui.label(s);
                }
            }
            n += 1;
        }
    }
    if rebuild {
        *state = open(sim, state.elm);
    }
}
