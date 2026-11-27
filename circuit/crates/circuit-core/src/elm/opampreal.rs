//! OpAmpRealElm (dump type 409): transistor-level op-amp (LM741 / LM324)
//! built as a CompositeElm. Port of OpAmpRealElm.java.

use super::capacitor::CapacitorElm;
use super::composite::{CompositeState, FLAG_ESCAPE};
use super::resistor::ResistorElm;
use super::transistor::TransistorElm;
use super::{draw_thick_line, draw_thick_polygon, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{escape, fmt_f64, Toks};
use crate::geom::{interp_point2, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

const MODEL_741_STRING: &str =
    "NTransistorElm 3 8 9\rNTransistorElm 2 8 10\rPTransistorElm 11 12 9\rPTransistorElm 11 13 10\rNTransistorElm 14 12 1\rNTransistorElm 14 13 5\rNTransistorElm 12 7 14\rPTransistorElm 8 8 7\rPTransistorElm 8 11 7\rNTransistorElm 17 11 16\rNTransistorElm 17 17 4\rPTransistorElm 18 18 7\rPTransistorElm 18 20 7\rNTransistorElm 20 7 25\rNTransistorElm 13 22 24\rNTransistorElm 21 20 22\rNTransistorElm 25 20 6\rNTransistorElm 24 22 23\rPTransistorElm 22 4 15\rNTransistorElm 23 13 4\rCapacitorElm 13 20\rResistorElm 15 6\rResistorElm 6 25\rResistorElm 4 1\rResistorElm 4 14\rResistorElm 4 5\rResistorElm 4 16\rResistorElm 4 24\rResistorElm 4 23\rResistorElm 17 18\rResistorElm 22 21\rResistorElm 21 20";
const MODEL_741_EXT: &[i32] = &[2, 3, 6, 7, 4];

const LM324_STRING: &str =
    "TransistorElm 1 2 3\rCurrentElm 4 3\rTransistorElm 2 2 5\rTransistorElm 2 6 5\rCapacitorElm 6 7\rCurrentElm 4 8\rCurrentElm 4 7\rTransistorElm 8 4 9\rTransistorElm 7 4 10\rTransistorElm 10 4 11\rTransistorElm 11 7 12\rResistorElm 11 12\rTransistorElm 7 5 12\rCurrentElm 12 5\rTransistorElm 6 5 8\rResistorElm 9 5\rTransistorElm 9 7 5\rTransistorElm 13 6 3";
const LM324_EXT: &[i32] = &[1, 13, 12, 4, 5];
const LM324_DUMP: &str =
    "0 -1 -0 0 10000/0 0.000006/0 1 0 0 100/0 1 0 0 100/0 1e-11 0/0 0.000004/0 0.0001/0 1 0 0 100/0 1 0 0 100/0 1 0 0 100/0 1 0 0 100/0 25/0 -1 0 0 100/0 0.00005/0 -1 0 0 100/0 10000/0 1 0 0 100/0 -1 0 0 10000";

const MODEL741_RESISTANCES: [f64; 11] = [50.0, 25.0, 1e3, 50e3, 1e3, 5e3, 50e3, 50.0, 39e3, 7500.0, 4500.0];

const MODEL_741: i32 = 0;
const FLAG_SWAP: u32 = 2;
const DEFAULT_CURRENT_LIMIT: f64 = 0.0231;
const OP_HEIGHT: i32 = 16;
const OP_WIDTH: i32 = 32;

pub struct OpAmpRealElm {
    pub b: ElmBase,
    comp: Option<CompositeState>,
    posts: Vec<Pt>,
    model_type: i32,
    slew_rate: f64,
    current_limit: f64,
    cap_value: f64,
    in1p: [Pt; 2],
    in2p: [Pt; 2],
    textp: [Pt; 2],
    rail1p: [Pt; 2],
    rail2p: [Pt; 2],
    triangle: Vec<Pt>,
    cur_counts: [f64; 5],
}

impl OpAmpRealElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = Self::blank(x, y, x, y, 0);
        e.slew_rate = 0.6;
        e.current_limit = DEFAULT_CURRENT_LIMIT;
        e.model_type = MODEL_741;
        e.init_model();
        e
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut Toks) -> Self {
        let mut e = Self::blank(x, y, x2, y2, f);
        e.slew_rate = toks.next_f64().unwrap_or(0.6);
        e.cap_value = toks.next_f64().unwrap_or(0.0);
        e.current_limit = toks.next_f64().unwrap_or(DEFAULT_CURRENT_LIMIT);
        e.model_type = toks.next_i32().unwrap_or(MODEL_741);
        e.init_model();
        e
    }

    fn blank(x: i32, y: i32, x2: i32, y2: i32, f: u32) -> Self {
        let mut b = ElmBase::from_dump(x, y, x2, y2, f, 5);
        b.no_diagonal = true;
        OpAmpRealElm {
            b,
            comp: None,
            posts: vec![Pt::new(0, 0); 5],
            model_type: MODEL_741,
            slew_rate: 0.6,
            current_limit: DEFAULT_CURRENT_LIMIT,
            cap_value: 0.0,
            in1p: [Pt::new(0, 0); 2],
            in2p: [Pt::new(0, 0); 2],
            textp: [Pt::new(0, 0); 2],
            rail1p: [Pt::new(0, 0); 2],
            rail2p: [Pt::new(0, 0); 2],
            triangle: Vec::new(),
            cur_counts: [0.0; 5],
        }
    }

    fn init_model(&mut self) {
        self.b.flags |= FLAG_ESCAPE;
        if self.model_type == MODEL_741 {
            self.init_741();
        } else {
            self.init_324();
        }
        self.cur_counts = [0.0; 5];
        self.set_points();
    }

    fn init_741(&mut self) {
        match CompositeState::load_composite(None, MODEL_741_STRING, MODEL_741_EXT, true) {
            Ok(c) => self.comp = Some(c),
            Err(_) => self.comp = None,
        }
        let n = self.comp.as_ref().map(|c| c.num_nodes).unwrap_or(5);
        self.b.alloc_nodes(n);
        let current_mult = self.current_limit / DEFAULT_CURRENT_LIMIT;
        let cap_value = self.cap_value;
        let slew_rate = self.slew_rate;
        if let Some(c) = self.comp.as_mut() {
            // capacitor at index 20
            if let Some(cap) = c.elms.get_mut(20).and_then(|e| e.as_any_mut().downcast_mut::<CapacitorElm>()) {
                cap.capacitance = 30e-12 / (slew_rate / 0.6);
                cap.volt_diff = cap_value;
            }
            for i in 0..11 {
                let r = MODEL741_RESISTANCES[i];
                if let Some(re) = c.elms.get_mut(21 + i).and_then(|e| e.as_any_mut().downcast_mut::<ResistorElm>()) {
                    re.resistance = r;
                }
            }
            if let Some(r21) = c.elms.get_mut(21).and_then(|e| e.as_any_mut().downcast_mut::<ResistorElm>()) {
                r21.resistance /= current_mult;
            }
            if let Some(r22) = c.elms.get_mut(22).and_then(|e| e.as_any_mut().downcast_mut::<ResistorElm>()) {
                r22.resistance /= current_mult;
            }
            for idx in [13usize, 18usize] {
                if let Some(t) = c.elms.get_mut(idx).and_then(|e| e.as_any_mut().downcast_mut::<TransistorElm>()) {
                    t.beta = current_mult * 100.0;
                }
            }
        }
    }

    fn init_324(&mut self) {
        // re-encode the "/"-separated model dump as escaped space tokens
        let joined = LM324_DUMP
            .split('/')
            .map(escape)
            .collect::<Vec<_>>()
            .join(" ");
        let mut toks = Toks::new(&joined);
        match CompositeState::load_composite(Some(&mut toks), LM324_STRING, LM324_EXT, true) {
            Ok(c) => self.comp = Some(c),
            Err(_) => self.comp = None,
        }
        let n = self.comp.as_ref().map(|c| c.num_nodes).unwrap_or(5);
        self.b.alloc_nodes(n);
        let current_mult = self.current_limit / DEFAULT_CURRENT_LIMIT;
        let cap_value = self.cap_value;
        let slew_rate = self.slew_rate;
        if let Some(c) = self.comp.as_mut() {
            if let Some(cap) = c.elms.get_mut(4).and_then(|e| e.as_any_mut().downcast_mut::<CapacitorElm>()) {
                cap.capacitance = 10e-12 / (slew_rate / 0.55);
                cap.volt_diff = cap_value;
            }
            if let Some(r11) = c.elms.get_mut(11).and_then(|e| e.as_any_mut().downcast_mut::<ResistorElm>()) {
                r11.resistance /= current_mult;
            }
            for idx in [9usize, 10usize, 12usize, 16usize] {
                if let Some(t) = c.elms.get_mut(idx).and_then(|e| e.as_any_mut().downcast_mut::<TransistorElm>()) {
                    t.beta = current_mult * 100.0;
                }
            }
        }
    }

    // index of the compensation capacitor (741: 20, 324: 4)
    fn cap_index(&self) -> usize {
        if self.model_type == MODEL_741 {
            20
        } else {
            4
        }
    }

    fn cap_voltdiff(&self) -> f64 {
        self.cap_value
    }

    // keep the dumped capacitor voltage in sync with the live sub-element
    fn sync_cap_value(&mut self) {
        let idx = self.cap_index();
        if let Some(c) = self.comp.as_mut() {
            if let Some(cap) = c.elms.get_mut(idx).and_then(|e| e.as_any_mut().downcast_mut::<CapacitorElm>()) {
                self.cap_value = cap.volt_diff;
            }
        }
    }
}

impl CircuitElm for OpAmpRealElm {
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
        ElmKind::OpAmpReal
    }
    fn dump_type(&self) -> u32 {
        409
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {}",
            fmt_f64(self.slew_rate),
            fmt_f64(self.cap_voltdiff()),
            fmt_f64(self.current_limit),
            self.model_type
        )
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        5
    }
    fn internal_node_count(&self) -> usize {
        match &self.comp {
            Some(c) => c.num_nodes - c.num_posts,
            None => 0,
        }
    }
    fn voltage_source_count(&self) -> usize {
        self.comp.as_ref().map(|c| c.voltage_source_count()).unwrap_or(0)
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        if let Some(c) = self.comp.as_mut() {
            c.set_voltage_source(n, v);
        }
    }
    fn set_node(&mut self, p: usize, n: usize) {
        if p < self.b.nodes.len() {
            self.b.nodes[p] = n;
        }
        if let Some(c) = self.comp.as_mut() {
            c.set_node(p, n);
        }
    }
    fn set_node_voltage(&mut self, n: usize, v: f64) {
        if n < self.b.volts.len() {
            self.b.volts[n] = v;
        }
        if let Some(c) = self.comp.as_mut() {
            c.set_node_voltage(n, v);
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        match &self.comp {
            Some(c) => c.get_connection(n1, n2, &self.b.nodes),
            None => true,
        }
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        match &self.comp {
            Some(c) => c.has_ground_connection(n1, &self.b.nodes),
            None => false,
        }
    }
    fn set_current(&mut self, vsn: usize, c: f64) {
        if let Some(comp) = self.comp.as_mut() {
            comp.set_current(vsn, c);
        }
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.comp.as_ref().map(|c| c.get_current_into_node(n)).unwrap_or(0.0)
    }
    fn get_power(&self) -> f64 {
        self.comp.as_ref().map(|c| c.get_power()).unwrap_or(0.0)
    }
    fn can_view_in_scope(&self) -> bool {
        false
    }
    fn reset(&mut self) {
        if let Some(c) = self.comp.as_mut() {
            c.reset();
        }
        for v in self.b.volts.iter_mut() {
            *v = 0.0;
        }
        self.cur_counts = [0.0; 5];
    }
    fn stamp(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.stamp(cx);
        }
    }
    fn start_iteration(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.start_iteration(cx);
        }
    }
    fn do_step(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.do_step(cx);
        }
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.step_finished(cx);
        }
        self.sync_cap_value();
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let mut ww = OP_WIDTH as f64;
        if ww > self.b.dn / 2.0 {
            ww = self.b.dn / 2.0;
        }
        self.b.calc_leads(ww * 2.0);
        let hs = OP_HEIGHT * self.b.dsign;
        let mut hsswap = hs;
        if self.b.flags & FLAG_SWAP != 0 {
            hsswap = -hsswap;
        }
        let (a, b) = interp_point2(self.b.point1, self.b.point2, 0.0, hsswap as f64);
        self.in1p[0] = a;
        self.in2p[0] = b;
        let (a, b) = interp_point2(self.b.lead1, self.b.lead2, 0.0, hsswap as f64);
        self.in1p[1] = a;
        self.in2p[1] = b;
        let (a, b) = interp_point2(self.b.lead1, self.b.lead2, 0.2, hsswap as f64);
        self.textp[0] = a;
        self.textp[1] = b;
        let grid = 16.0; // sim.gridSize default
        let rail_pos = 0.5 - ((self.b.dn / 2.0) % grid) / (ww * 2.0);
        let (r1, r2) = interp_point2(self.b.lead1, self.b.lead2, rail_pos, (hs * 2) as f64 * (1.0 - rail_pos));
        self.rail1p[1] = r1;
        self.rail2p[1] = r2;
        let (r1, r2) = interp_point2(self.b.lead1, self.b.lead2, rail_pos, (hs * 2) as f64);
        self.rail1p[0] = r1;
        self.rail2p[0] = r2;
        let (t0, t1) = interp_point2(self.b.lead1, self.b.lead2, 0.0, (hs * 2) as f64);
        self.triangle = vec![t0, t1, self.b.lead2];
        self.posts[0] = self.in1p[0];
        self.posts[1] = self.in2p[0];
        self.posts[2] = self.b.point2;
        self.posts[3] = self.rail1p[0];
        self.posts[4] = self.rail2p[0];
        self.b.set_bbox_w(self.b.point1, self.b.point2, (OP_HEIGHT * 2) as f64);
    }

    fn get_post(&self, n: usize) -> Pt {
        self.posts.get(n).copied().unwrap_or(Pt::new(0, 0))
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.set_voltage_color(g, self.b.volts.get(0).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in1p[0], self.in1p[1]);
        self.set_voltage_color(g, self.b.volts.get(1).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in2p[0], self.in2p[1]);
        self.set_voltage_color(g, self.b.volts.get(2).copied().unwrap_or(0.0));
        draw_thick_line(g, self.b.lead2, self.b.point2);
        self.set_voltage_color(g, self.b.volts.get(3).copied().unwrap_or(0.0));
        draw_thick_line(g, self.rail1p[0], self.rail1p[1]);
        self.set_voltage_color(g, self.b.volts.get(4).copied().unwrap_or(0.0));
        draw_thick_line(g, self.rail2p[0], self.rail2p[1]);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        self.set_power_color_w(g, 1.0);
        let tri = self.triangle.clone();
        draw_thick_polygon(g, &tri);
        g.g.text("-", self.textp[0].x as f64, self.textp[0].y as f64 - 2.0 + 14.0 / 3.0, 14.0);
        g.g.text("+", self.textp[1].x as f64, self.textp[1].y as f64 + 14.0 / 3.0, 14.0);
        for i in 0..5 {
            self.cur_counts[i] = self.update_dot_count_cur(g, self.get_current_into_node(i), self.cur_counts[i]);
        }
        self.draw_dots(g, self.in1p[1], self.in1p[0], self.cur_counts[0]);
        self.draw_dots(g, self.in2p[1], self.in2p[0], self.cur_counts[1]);
        self.draw_dots(g, self.b.lead2, self.b.point2, self.cur_counts[2]);
        self.draw_dots(g, self.rail1p[0], self.rail1p[1], -self.cur_counts[3]);
        self.draw_dots(g, self.rail2p[0], self.rail2p[1], -self.cur_counts[4]);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        let tname = if self.model_type == MODEL_741 { "LM741" } else { "LM324" };
        arr.push(format!("op-amp ({})", tname));
        arr.push(format!("V+ = {}", get_voltage_text(self.b.volts.get(1).copied().unwrap_or(0.0))));
        arr.push(format!("V- = {}", get_voltage_text(self.b.volts.get(0).copied().unwrap_or(0.0))));
        arr.push(format!("Vout = {}", get_voltage_text(self.b.volts.get(2).copied().unwrap_or(0.0))));
        arr.push(format!("Iout = {}", get_current_text(self.get_current_into_node(2))));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Slew Rate (V/usec)", self.slew_rate)),
            1 => Some(EditInfo::value("Output Current Limit (A)", self.current_limit)),
            2 => Some(EditInfo::checkbox("Swap Inputs", self.b.flags & FLAG_SWAP != 0)),
            3 => Some(EditInfo::choice(
                "Model",
                vec!["LM741".to_string(), "LM324".to_string()],
                self.model_type as usize,
            )),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.slew_rate = *x;
                    self.init_model();
                    return true;
                }
            }
            1 => {
                if let EditValue::Num(x) = v {
                    self.current_limit = *x;
                    self.init_model();
                    return true;
                }
            }
            2 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.b.flags |= FLAG_SWAP;
                    } else {
                        self.b.flags &= !FLAG_SWAP;
                    }
                    self.set_points();
                    return true;
                }
            }
            3 => {
                if let EditValue::Choice(i) = v {
                    self.model_type = *i as i32;
                    self.cap_value = 0.0;
                    self.init_model();
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}
