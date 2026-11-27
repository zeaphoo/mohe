//! CustomLogicModel + CustomLogicElm (dump type 208),
//! port of CustomLogicModel.java / CustomLogicElm.java.
//! Chip geometry/drawing is inlined (Java inherits ChipElm).

use std::sync::Mutex;

use super::{EditInfo, EditKind, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{escape, fmt_f64, unescape, Toks};
use crate::geom::Pt;
use crate::unitfmt::get_voltage_text;

pub const FLAG_SCHMITT: i32 = 1;
// ChipElm flags
const FLAG_SMALL: u32 = 1;
const FLAG_FLIP_X: u32 = 1024;
const FLAG_FLIP_Y: u32 = 2048;
// ChipElm sides
const SIDE_W: i32 = 2;
const SIDE_E: i32 = 3;

// Java CustomLogicElm.lastModelName
static LAST_MODEL_NAME: Mutex<String> = Mutex::new(String::new());

fn last_model_name() -> String {
    let g = LAST_MODEL_NAME.lock().unwrap();
    if g.is_empty() {
        "default".to_string()
    } else {
        g.clone()
    }
}

fn array_to_list(arr: &[String]) -> String {
    arr.join(",")
}

fn list_to_array(s: &str) -> Vec<String> {
    // Java "".split(",") returns [""]; str::split matches that
    s.split(',').map(|x| x.to_string()).collect()
}

#[derive(Clone, Debug)]
pub struct CustomLogicModel {
    pub flags: i32,
    pub name: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub info_text: String,
    pub rules: String,
    pub rules_left: Vec<String>,
    pub rules_right: Vec<String>,
    pub dumped: bool,
    pub tri_state: bool,
}

impl CustomLogicModel {
    // Java getModelWithName: fresh model with default A,B/C,D pins
    pub fn new_named(name: &str) -> Self {
        CustomLogicModel {
            flags: 0,
            name: name.to_string(),
            inputs: list_to_array("A,B"),
            outputs: list_to_array("C,D"),
            info_text: if name == "default" {
                "custom logic".to_string()
            } else {
                name.to_string()
            },
            rules: String::new(),
            rules_left: Vec::new(),
            rules_right: Vec::new(),
            dumped: false,
            tri_state: false,
        }
    }

    // Parse a '!' model line (with or without the leading "! ")
    pub fn from_line(line: &str) -> Option<Self> {
        let line = line.strip_prefix('!').unwrap_or(line);
        let mut toks = Toks::new(line);
        let name = unescape(toks.next_str()?);
        let flags = toks.next_i32()?;
        let inputs = list_to_array(&unescape(toks.next_str()?));
        let outputs = list_to_array(&unescape(toks.next_str()?));
        let info_text = unescape(toks.next_str()?);
        let rules = unescape(toks.next_str()?);
        let mut m = CustomLogicModel {
            flags,
            name,
            inputs,
            outputs,
            info_text,
            rules,
            rules_left: Vec::new(),
            rules_right: Vec::new(),
            dumped: false,
            tri_state: false,
        };
        let _ = m.parse_rules();
        Some(m)
    }

    // Java dump() content minus the leading "! "
    pub fn to_line(&self) -> String {
        let mut rules = self.rules.clone();
        if !rules.is_empty() && !rules.ends_with('\n') {
            rules.push('\n');
        }
        format!(
            "{} {} {} {} {} {}",
            escape(&self.name),
            self.flags,
            escape(&array_to_list(&self.inputs)),
            escape(&array_to_list(&self.outputs)),
            escape(&self.info_text),
            escape(&rules)
        )
    }

    // Java dump(): "! " + to_line, marks dumped (and normalizes trailing \n)
    pub fn dump(&mut self) -> String {
        self.dumped = true;
        if !self.rules.is_empty() && !self.rules.ends_with('\n') {
            self.rules.push('\n');
        }
        format!("! {}", self.to_line())
    }

    // Java parseRules; returns first error message but keeps partial rules
    pub fn parse_rules(&mut self) -> Result<(), String> {
        let lines: Vec<&str> = self.rules.split('\n').collect();
        self.rules_left = Vec::new();
        self.rules_right = Vec::new();
        self.tri_state = false;
        for (i, line) in lines.iter().enumerate() {
            let s = line.trim_end_matches('\r').to_lowercase();
            if s.is_empty() || s.starts_with('#') {
                continue;
            }
            let stripped = s.replace(' ', "");
            let s0: Vec<&str> = stripped.split('=').collect();
            if s0.len() != 2 {
                return Err(format!("Error on line {} of model description", i + 1));
            }
            if s0[0].len() < self.inputs.len() {
                return Err(format!(
                    "Model must have >= {} digits on left side",
                    self.inputs.len()
                ));
            }
            if s0[0].len() > self.inputs.len() + self.outputs.len() {
                return Err(format!(
                    "Model must have <= {} digits on left side",
                    self.inputs.len() + self.outputs.len()
                ));
            }
            if s0[1].len() != self.outputs.len() {
                return Err(format!(
                    "Model must have {} digits on right side",
                    self.outputs.len()
                ));
            }
            let rl = s0[0];
            let mut used = [false; 26];
            let mut new_rl = String::new();
            for x in rl.chars() {
                if x == '?' || x == '+' || x == '-' || x == '0' || x == '1' {
                    new_rl.push(x);
                    continue;
                }
                if !('a'..='z').contains(&x) {
                    return Err(format!("Error on line {} of model description", i + 1));
                }
                let idx = (x as u32 - 'a' as u32) as usize;
                // if a letter appears twice, capitalize it the 2nd time so we can compare
                if used[idx] {
                    new_rl.push((x as u32 + 'A' as u32 - 'a' as u32) as u8 as char);
                    continue;
                }
                used[idx] = true;
                new_rl.push(x);
            }
            let rr = s0[1];
            if rr.contains('_') {
                self.tri_state = true;
            }
            self.rules_left.push(new_rl);
            self.rules_right.push(rr.to_string());
        }
        Ok(())
    }

    // edit-dialog entries for the model (Java getEditInfo)
    pub fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::text("Inputs", array_to_list(&self.inputs))),
            1 => Some(EditInfo::text("Outputs", array_to_list(&self.outputs))),
            2 => Some(EditInfo::text("Info Text", self.info_text.clone())),
            3 => Some(EditInfo::text("Definition", self.rules.clone())),
            _ => None,
        }
    }

    pub fn set_edit_value(&mut self, n: usize, v: &EditValue) {
        if let EditValue::Text(t) = v {
            match n {
                0 => self.inputs = list_to_array(t),
                1 => self.outputs = list_to_array(t),
                2 => self.info_text = t.clone(),
                3 => {
                    self.rules = t.clone();
                    let _ = self.parse_rules();
                }
                _ => {}
            }
        }
        if n == 4 {
            if let EditValue::Bool(b) = v {
                if *b {
                    self.flags |= FLAG_SCHMITT;
                } else {
                    self.flags &= !FLAG_SCHMITT;
                }
            }
        }
    }
}

// ---- chip pin (port of ChipElm.Pin, subset used by CustomLogicElm) ----

#[derive(Clone, Debug)]
struct ChipPin {
    pos: i32,
    side: i32,
    text: String,
    line_over: bool,
    clock: bool,
    output: bool,
    value: bool,
    volt_source: usize,
    post: Pt,
    stub: Pt,
    textloc: Pt,
    curcount: f64,
    current: f64,
}

impl ChipPin {
    fn new(pos: i32, side: i32, text: &str) -> Self {
        ChipPin {
            pos,
            side,
            text: text.to_string(),
            line_over: false,
            clock: false,
            output: false,
            value: false,
            volt_source: 0,
            post: Pt::new(0, 0),
            stub: Pt::new(0, 0),
            textloc: Pt::new(0, 0),
            curcount: 0.0,
            current: 0.0,
        }
    }

    fn fix_name(&mut self) {
        if let Some(stripped) = self.text.strip_prefix('/') {
            self.text = stripped.to_string();
            self.line_over = true;
        }
        if self.text.eq_ignore_ascii_case("clk") {
            self.text = String::new();
            self.clock = true;
        }
    }

    // port of Pin.setPoint
    fn set_point(
        &mut self,
        mut px: i32,
        mut py: i32,
        mut dx: i32,
        mut dy: i32,
        mut dax: i32,
        mut day: i32,
        mut sx: i32,
        mut sy: i32,
        flags: u32,
        cspc: i32,
        cspc2: i32,
        size_x: i32,
        size_y: i32,
    ) {
        if flags & FLAG_FLIP_X != 0 {
            dx = -dx;
            dax = -dax;
            px += cspc2 * (size_x - 1);
            sx = -sx;
        }
        if flags & FLAG_FLIP_Y != 0 {
            dy = -dy;
            day = -day;
            py += cspc2 * (size_y - 1);
            sy = -sy;
        }
        let xa = px + cspc2 * dx * self.pos + sx;
        let ya = py + cspc2 * dy * self.pos + sy;
        self.post = Pt::new(xa + dax * cspc2, ya + day * cspc2);
        self.stub = Pt::new(xa + dax * cspc, ya + day * cspc);
        self.textloc = Pt::new(xa, ya);
    }
}

pub struct CustomLogicElm {
    pub b: ElmBase,
    pub model_name: String,
    pub model: Option<CustomLogicModel>,
    pins: Vec<ChipPin>,
    post_count: usize,
    input_count: usize,
    output_count: usize,
    last_values: Vec<bool>,
    pattern_values: Vec<bool>,
    high_impedance: Vec<bool>,
    csize: i32,
    cspc: i32,
    cspc2: i32,
    size_x: i32,
    size_y: i32,
    rect: Vec<Pt>,
}

impl CustomLogicElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = Self::blank(x, y, x, y, 0);
        e.model_name = last_model_name();
        e.model = Some(CustomLogicModel::new_named(&e.model_name.clone()));
        e.setup_pins();
        e.b.alloc_nodes(e.post_count);
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut Toks,
        models: &[CustomLogicModel],
    ) -> Self {
        let mut e = Self::blank(x, y, x2, y2, f);
        e.model_name = unescape(toks.next_str().unwrap_or("default"));
        e.update_models(models);
        for i in 0..e.post_count {
            if e.pins[i].output {
                let v = toks.next_f64().unwrap_or(0.0);
                e.b.volts[i] = v;
                e.pins[i].value = v > 2.5;
            }
        }
        e
    }

    fn blank(x: i32, y: i32, x2: i32, y2: i32, f: u32) -> Self {
        let mut b = ElmBase::from_dump(x, y, x2, y2, f, 0);
        b.no_diagonal = true;
        CustomLogicElm {
            b,
            model_name: "default".to_string(),
            model: None,
            pins: Vec::new(),
            post_count: 0,
            input_count: 0,
            output_count: 0,
            last_values: Vec::new(),
            pattern_values: vec![false; 26],
            high_impedance: Vec::new(),
            csize: 2,
            cspc: 16,
            cspc2: 32,
            size_x: 0,
            size_y: 0,
            rect: Vec::new(),
        }
    }

    // Java ChipElm.setSize
    fn set_size(&mut self, s: i32) {
        self.csize = s;
        self.cspc = 8 * s;
        self.cspc2 = self.cspc * 2;
        self.b.flags &= !FLAG_SMALL;
        if s == 1 {
            self.b.flags |= FLAG_SMALL;
        }
    }

    // resolve model from registry slice (Java updateModels)
    pub fn update_models(&mut self, models: &[CustomLogicModel]) {
        self.model = models
            .iter()
            .find(|m| m.name == self.model_name)
            .cloned()
            .or_else(|| {
                // getModelWithNameOrCopy: clone old model under the new name
                self.model.as_ref().map(|m| {
                    let mut c = m.clone();
                    c.name = self.model_name.clone();
                    c.info_text = self.model_name.clone();
                    c.dumped = false;
                    c
                })
            })
            .or_else(|| Some(CustomLogicModel::new_named(&self.model_name.clone())));
        self.setup_pins();
        self.b.alloc_nodes(self.post_count);
        self.set_points();
    }

    fn setup_pins(&mut self) {
        let model = match self.model.clone() {
            Some(m) => m,
            None => {
                self.post_count = 0; // Java: postCount = bits (0 here)
                return;
            }
        };
        self.input_count = model.inputs.len();
        self.output_count = model.outputs.len();
        self.size_y = self.input_count.max(self.output_count) as i32;
        if self.size_y == 0 {
            self.size_y = 1;
        }
        self.size_x = 2;
        self.post_count = self.input_count + self.output_count;
        self.pins = Vec::with_capacity(self.post_count);
        for i in 0..self.input_count {
            let mut p = ChipPin::new(i as i32, SIDE_W, &model.inputs[i]);
            p.fix_name();
            self.pins.push(p);
        }
        for i in 0..self.output_count {
            let mut p = ChipPin::new(i as i32, SIDE_E, &model.outputs[i]);
            p.output = true;
            p.fix_name();
            self.pins.push(p);
        }
        self.last_values = vec![false; self.post_count];
        self.pattern_values = vec![false; 26];
        self.high_impedance = vec![false; self.post_count];
        self.set_size(if self.b.flags & FLAG_SMALL != 0 { 1 } else { 2 });
    }

    fn has_tri_state(&self) -> bool {
        self.model.as_ref().map(|m| m.tri_state).unwrap_or(false)
    }

    // Java execute(): rule matching
    fn execute(&mut self) {
        let (rules_left, rules_right) = match &self.model {
            Some(m) => (m.rules_left.clone(), m.rules_right.clone()),
            None => return,
        };
        let input_count = self.input_count;
        for i in 0..rules_left.len() {
            let rl: Vec<char> = rules_left[i].chars().collect();
            let mut j = 0;
            while j < rl.len() {
                let x = rl[j];
                if x == '0' || x == '1' {
                    if self.pins[j].value == (x == '1') {
                        j += 1;
                        continue;
                    }
                    break;
                }
                if x == '?' {
                    j += 1;
                    continue;
                }
                if x == '+' {
                    if self.pins[j].value && !self.last_values[j] {
                        j += 1;
                        continue;
                    }
                    break;
                }
                if x == '-' {
                    if !self.pins[j].value && self.last_values[j] {
                        j += 1;
                        continue;
                    }
                    break;
                }
                if ('a'..='z').contains(&x) {
                    self.pattern_values[(x as u32 - 'a' as u32) as usize] = self.pins[j].value;
                    j += 1;
                    continue;
                }
                // Java compares x >= 'A' && x <= 'z' (includes [\]^_`)
                if x >= 'A' && x <= 'z' {
                    if self.pattern_values[(x as u32 - 'A' as u32) as usize] != self.pins[j].value {
                        break;
                    }
                    j += 1;
                    continue;
                }
                break;
            }
            if j != rl.len() {
                continue;
            }
            // success: apply right side
            let rr: Vec<char> = rules_right[i].chars().collect();
            for (j, x) in rr.iter().enumerate() {
                self.high_impedance[j + input_count] = false;
                if ('a'..='z').contains(x) {
                    self.pins[j + input_count].value =
                        self.pattern_values[(*x as u32 - 'a' as u32) as usize];
                } else if *x == '_' {
                    self.high_impedance[j + input_count] = true;
                } else {
                    self.pins[j + input_count].value = *x == '1';
                }
            }
            // save values for transition checking
            for j in 0..self.post_count {
                self.last_values[j] = self.pins[j].value;
            }
            break;
        }
    }
}

impl CircuitElm for CustomLogicElm {
    fn base(&self) -> &ElmBase {
        &self.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::CustomLogic
    }
    fn dump_type(&self) -> u32 {
        208
    }
    fn dump_extra(&self) -> String {
        let mut s = escape(&self.model_name);
        // Java: can't reuse ChipElm dump; output pin voltages follow the name
        for i in 0..self.post_count {
            if self.pins[i].output {
                s.push(' ');
                s.push_str(&fmt_f64(self.b.volts[i]));
            }
        }
        s
    }
    fn dump_model(&mut self, _models: &mut crate::elm::models::ModelRegistry) -> Option<String> {
        // element holds its own model clone; orchestrator dedups identical lines
        if let Some(m) = self.model.as_mut() {
            if !m.dumped {
                return Some(m.dump());
            }
        }
        None
    }
    fn clear_dumped_flags(&mut self) {
        if let Some(m) = self.model.as_mut() {
            m.dumped = false;
        }
    }

    fn non_linear(&self) -> bool {
        self.has_tri_state()
    }
    fn post_count(&self) -> usize {
        self.post_count
    }
    fn voltage_source_count(&self) -> usize {
        self.output_count
    }
    fn internal_node_count(&self) -> usize {
        // tri-state outputs need internal nodes for the series resistor
        if self.has_tri_state() {
            self.output_count
        } else {
            0
        }
    }
    fn set_voltage_source(&mut self, mut j: usize, vs: usize) {
        for p in self.pins.iter_mut() {
            if p.output {
                if j == 0 {
                    p.volt_source = vs;
                    return;
                }
                j -= 1;
            }
        }
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        self.pins.get(n1).map(|p| p.output).unwrap_or(false)
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.pins.get(n).map(|p| p.current).unwrap_or(0.0)
    }
    fn set_current(&mut self, vsn: usize, c: f64) {
        for p in self.pins.iter_mut() {
            if p.output && p.volt_source == vsn {
                p.current = c;
            }
        }
    }

    fn reset(&mut self) {
        for i in 0..self.post_count {
            self.pins[i].value = false;
            self.pins[i].curcount = 0.0;
            self.b.volts[i] = 0.0;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let add = if self.has_tri_state() {
            self.output_count
        } else {
            0
        };
        for i in 0..self.post_count {
            if self.pins[i].output {
                let vs = self.pins[i].volt_source;
                cx.stamp_voltage_source_var(0, self.b.nodes[i + add], vs);
                if self.has_tri_state() {
                    cx.stamp_non_linear(self.b.nodes[i + add]);
                    cx.stamp_non_linear(self.b.nodes[i]);
                }
            }
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        for i in 0..self.post_count {
            if !self.pins[i].output {
                self.pins[i].value = self.b.volts[i] > 2.5;
            }
        }
        self.execute();
        let add = if self.has_tri_state() {
            self.output_count
        } else {
            0
        };
        for i in 0..self.post_count {
            if self.pins[i].output {
                let v = if self.pins[i].value { 5.0 } else { 0.0 };
                let vs = self.pins[i].volt_source;
                cx.update_voltage_source(0, self.b.nodes[i + add], vs, v);
                if self.has_tri_state() {
                    let r = if self.high_impedance[i] { 1e8 } else { 1e-3 };
                    cx.stamp_resistor(self.b.nodes[i + add], self.b.nodes[i], r);
                }
            }
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        // port of ChipElm.setPoints
        let cspc = self.cspc;
        let cspc2 = self.cspc2;
        let x0 = self.b.x + cspc2;
        let y0 = self.b.y;
        let xr = x0 - cspc;
        let yr = y0 - cspc;
        let xs = self.size_x * cspc2;
        let ys = self.size_y * cspc2;
        self.rect = vec![
            Pt::new(xr, yr),
            Pt::new(xr + xs, yr),
            Pt::new(xr + xs, yr + ys),
            Pt::new(xr, yr + ys),
        ];
        self.b.set_bbox(xr, yr, xr + xs, yr + ys);
        let flags = self.b.flags;
        let (sx_, sy_) = (self.size_x, self.size_y);
        for p in self.pins.iter_mut() {
            match p.side {
                0 => p.set_point(x0, y0, 1, 0, 0, -1, 0, 0, flags, cspc, cspc2, sx_, sy_),
                1 => p.set_point(x0, y0, 1, 0, 0, 1, 0, ys - cspc2, flags, cspc, cspc2, sx_, sy_),
                SIDE_W => p.set_point(x0, y0, 0, 1, -1, 0, 0, 0, flags, cspc, cspc2, sx_, sy_),
                SIDE_E => {
                    p.set_point(x0, y0, 0, 1, 1, 0, xs - cspc2, 0, flags, cspc, cspc2, sx_, sy_)
                }
                _ => {}
            }
        }
    }

    fn get_post(&self, n: usize) -> Pt {
        self.pins[n].post
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        // port of ChipElm.drawChip
        for i in 0..self.post_count {
            let (post, stub, current, curcount) = (
                self.pins[i].post,
                self.pins[i].stub,
                self.pins[i].current,
                self.pins[i].curcount,
            );
            let v = self.b.volts[i];
            self.set_voltage_color(g, v);
            super::draw_thick_line(g, post, stub);
            let cc = self.update_dot_count_cur(g, current, curcount);
            self.pins[i].curcount = cc;
            self.draw_dots(g, stub, post, cc);
            g.g.set_color(g.white_color());
            let text = self.pins[i].text.clone();
            let line_over = self.pins[i].line_over;
            let max_w = 10.0 * self.csize as f64;
            let mut fsz = max_w;
            let mut sw = g.g.text_width(&text, fsz);
            // Java shrinks the font until the label fits
            while sw > max_w && fsz > 4.0 {
                fsz -= 2.0;
                sw = g.g.text_width(&text, fsz);
            }
            let tl = self.pins[i].textloc;
            g.g.text(&text, (tl.x as f64) - sw / 2.0, tl.y as f64 + fsz / 2.0, fsz);
            if line_over {
                let ya = tl.y as f64 - fsz / 2.0;
                g.g.line(
                    tl.x - (sw / 2.0) as i32,
                    ya as i32,
                    tl.x + (sw / 2.0) as i32,
                    ya as i32,
                );
            }
        }
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        let rect = self.rect.clone();
        super::draw_thick_polygon(g, &rect);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        // Java ChipElm.getInfo with arr[0] replaced by model.infoText
        arr.push(
            self.model
                .as_ref()
                .map(|m| m.info_text.clone())
                .unwrap_or_else(|| "custom logic".to_string()),
        );
        for i in 0..self.post_count {
            let p = &self.pins[i];
            let mut t = p.text.clone();
            if p.line_over {
                t.push('\'');
            }
            if p.clock {
                t = "Clk".to_string();
            }
            let entry = format!("{} = {}", t, get_voltage_text(self.b.volts[i]));
            if i % 2 == 0 {
                arr.push(entry);
            } else if let Some(last) = arr.last_mut() {
                last.push_str("; ");
                last.push_str(&entry);
            }
        }
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::checkbox("Flip X", self.b.flags & FLAG_FLIP_X != 0)),
            1 => Some(EditInfo::checkbox("Flip Y", self.b.flags & FLAG_FLIP_Y != 0)),
            2 => {
                let mut ei = EditInfo::text("Model Name", self.model_name.clone());
                ei.no_sliders = true; // Java disallowSliders
                Some(ei)
            }
            3 => Some(EditInfo {
                name: "Edit Model".to_string(),
                kind: EditKind::Button,
                no_sliders: false,
                new_dialog: false,
            }),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.b.flags |= FLAG_FLIP_X;
                    } else {
                        self.b.flags &= !FLAG_FLIP_X;
                    }
                    self.set_points();
                }
            }
            1 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.b.flags |= FLAG_FLIP_Y;
                    } else {
                        self.b.flags &= !FLAG_FLIP_Y;
                    }
                    self.set_points();
                }
            }
            2 => {
                if let EditValue::Text(t) = v {
                    *LAST_MODEL_NAME.lock().unwrap() = t.clone();
                    self.model_name = t.clone();
                    // getModelWithNameOrCopy semantics without a global registry
                    let mut m = self
                        .model
                        .clone()
                        .unwrap_or_else(|| CustomLogicModel::new_named(t));
                    m.name = t.clone();
                    m.info_text = t.clone();
                    self.model = Some(m);
                    self.setup_pins();
                    self.b.alloc_nodes(self.post_count);
                    self.set_points();
                }
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_line_round_trip() {
        let line = r#"dflipflop 0 A,B Q,/Q 74HC74 01\q10\n10\q01\n"#;
        let m = CustomLogicModel::from_line(line).unwrap();
        assert_eq!(m.name, "dflipflop");
        assert_eq!(m.inputs, vec!["A", "B"]);
        assert_eq!(m.outputs, vec!["Q", "/Q"]);
        assert_eq!(m.rules_left.len(), 2);
        assert_eq!(m.to_line(), line);
    }

    #[test]
    fn rules_parsing() {
        let mut m = CustomLogicModel::new_named("test");
        m.inputs = list_to_array("A,B");
        m.outputs = list_to_array("C");
        m.rules = "00=0\n01=1\n10=1\n11=0\n".to_string();
        assert!(m.parse_rules().is_ok());
        assert_eq!(m.rules_left.len(), 4);
        // duplicate letters get capitalized
        m.rules = "aa=0\n".to_string();
        m.parse_rules().unwrap();
        assert_eq!(m.rules_left[0], "aA");
        // tri-state detection
        m.rules = "0?=_\n".to_string();
        m.parse_rules().unwrap();
        assert!(m.tri_state);
    }
}
