//! CC2Elm + CC2NegElm, port of CC2Elm.java (dump type 179).

use std::any::Any;

use super::chip::{chip_drag, flip_edit_info, apply_flip, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::fmt_f64;
use crate::geom::{Grid, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub struct CC2Elm {
    pub b: ElmBase,
    pub chip: ChipElm,
    pub gain: f64,
}

impl CC2Elm {
    pub fn new(x: i32, y: i32) -> Self {
        Self::new_gain(x, y, 1.0)
    }

    // Java CC2Elm(xx, yy, g) / CC2NegElm
    pub fn new_gain(x: i32, y: i32, gain: f64) -> Self {
        let mut e = CC2Elm {
            b: ElmBase::new(x, y, 0, 3),
            chip: ChipElm::new(),
            gain,
        };
        e.setup_pins();
        e.chip.set_size(2);
        let n = e.post_count();
        e.b.alloc_nodes(n);
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let mut e = CC2Elm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 3),
            chip: ChipElm::new(),
            gain: 1.0,
        };
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e.gain = toks.next_f64().unwrap_or(1.0);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 3;
        let mut p0 = ChipPin::new(0, SIDE_W, "X");
        p0.output = true;
        let p1 = ChipPin::new(2, SIDE_W, "Y");
        let p2 = ChipPin::new(1, SIDE_E, "Z");
        self.chip.pins = vec![p0, p1, p2];
    }
}

impl CircuitElm for CC2Elm {
    fn base(&self) -> &ElmBase {
        &self.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Cc2
    }
    fn dump_type(&self) -> u32 {
        179
    }
    fn dump_extra(&self) -> String {
        let mut s = self.chip.dump_chip(&self.b.volts, false);
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&fmt_f64(self.gain));
        s
    }

    fn post_count(&self) -> usize {
        3
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        self.chip.set_voltage_source(n, v);
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        self.chip.pins[n1].output
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.chip.pins[n].current
    }
    fn set_current(&mut self, vn: usize, c: f64) {
        self.chip.set_current(vn, c);
    }

    fn reset(&mut self) {
        self.chip.reset(&mut self.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let vs = self.chip.pins[0].volt_source;
        // X voltage = Y voltage
        cx.stamp_voltage_source_var(0, self.b.nodes[0], vs);
        cx.stamp_vcvs(0, self.b.nodes[1], 1.0, vs);
        // Z current = gain * X current
        cx.stamp_cccs(0, self.b.nodes[2], vs, self.gain);
    }
    // Java ChipElm default doStep (no execute override)
    fn do_step(&mut self, cx: &mut Cx) {
        self.chip.update_input_values(&self.b.volts);
        self.chip.write_outputs(cx, &self.b.nodes);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.chip.set_points(&mut self.b);
    }
    fn get_post(&self, n: usize) -> Pt {
        self.chip.get_post(n)
    }
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.b, xx, yy, grid);
        self.set_points();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let gain = self.gain;
        self.chip.pins[2].current = self.chip.pins[0].current * gain;
        let volts = self.b.volts.clone();
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &volts, hl);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(if self.gain == 1.0 { "CCII+" } else { "CCII-" }.to_string());
        arr.push(format!("X,Y = {}", get_voltage_text(self.b.volts[0])));
        arr.push(format!("Z = {}", get_voltage_text(self.b.volts[2])));
        arr.push(format!("I = {}", get_current_text(self.chip.pins[0].current)));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        flip_edit_info(n, self.b.flags)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if apply_flip(&mut self.b.flags, n, v) {
            self.set_points();
        }
        false
    }
}

// CC2NegElm: same dump type/class as CC2Elm, gain = -1
pub struct CC2NegElm(pub CC2Elm);

impl CC2NegElm {
    pub fn new(x: i32, y: i32) -> Self {
        CC2NegElm(CC2Elm::new_gain(x, y, -1.0))
    }
}

impl CircuitElm for CC2NegElm {
    fn base(&self) -> &ElmBase {
        &self.0.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.0.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Cc2
    }
    fn dump_type(&self) -> u32 {
        179
    }
    fn dump_extra(&self) -> String {
        self.0.dump_extra()
    }
    fn post_count(&self) -> usize {
        3
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        self.0.set_voltage_source(n, v)
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        self.0.has_ground_connection(n1)
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.0.get_current_into_node(n)
    }
    fn set_current(&mut self, vn: usize, c: f64) {
        self.0.set_current(vn, c)
    }
    fn reset(&mut self) {
        self.0.reset()
    }
    fn stamp(&mut self, cx: &mut Cx) {
        self.0.stamp(cx)
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.0.do_step(cx)
    }
    fn set_points(&mut self) {
        self.0.set_points()
    }
    fn get_post(&self, n: usize) -> Pt {
        self.0.get_post(n)
    }
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        self.0.drag(xx, yy, grid)
    }
    fn draw(&mut self, g: &mut DrawCtx) {
        self.0.draw(g)
    }
    fn get_info(&self, arr: &mut Vec<String>) {
        self.0.get_info(arr)
    }
    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.0.get_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.0.set_edit_value(n, v)
    }
}
