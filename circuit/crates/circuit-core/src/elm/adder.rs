//! HalfAdderElm / FullAdderElm, ports of HalfAdderElm.java (dump type 195)
//! and FullAdderElm.java (dump type 196).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct HalfAdderElm {
    pub b: ElmBase,
    pub chip: ChipElm,
}

impl HalfAdderElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = HalfAdderElm {
            b: ElmBase::new(x, y, 0, 4),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(2);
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
        let mut e = HalfAdderElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 4),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 2;
        let mut s = ChipPin::new(0, SIDE_E, "S");
        s.output = true;
        let mut c = ChipPin::new(1, SIDE_E, "C");
        c.output = true;
        let a = ChipPin::new(0, SIDE_W, "A");
        let b = ChipPin::new(1, SIDE_W, "B");
        self.chip.pins = vec![s, c, a, b];
        self.b.alloc_nodes(4);
    }

    fn execute(&mut self) {
        let (va, vb) = (self.chip.pins[2].value, self.chip.pins[3].value);
        self.chip.pins[0].value = va ^ vb;
        self.chip.pins[1].value = va && vb;
    }
}

impl CircuitElm for HalfAdderElm {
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
        ElmKind::HalfAdder
    }
    fn dump_type(&self) -> u32 {
        195
    }

    fn post_count(&self) -> usize {
        4
    }
    fn voltage_source_count(&self) -> usize {
        2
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

    fn stamp(&mut self, cx: &mut Cx) {
        self.chip.stamp(cx, &self.b.nodes);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.chip.update_input_values(&self.b.volts);
        self.execute();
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
        let volts = self.b.volts.clone();
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &volts, hl);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.chip.get_info("Half Adder", &self.b.volts, arr);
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

pub struct FullAdderElm {
    pub b: ElmBase,
    pub chip: ChipElm,
}

impl FullAdderElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = FullAdderElm {
            b: ElmBase::new(x, y, 0, 5),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(2);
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
        let mut e = FullAdderElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 5),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 3;
        let mut s = ChipPin::new(2, SIDE_E, "S");
        s.output = true;
        let mut c = ChipPin::new(0, SIDE_E, "C");
        c.output = true;
        let a = ChipPin::new(0, SIDE_W, "A");
        let b = ChipPin::new(1, SIDE_W, "B");
        let cin = ChipPin::new(2, SIDE_W, "Cin");
        self.chip.pins = vec![s, c, a, b, cin];
        self.b.alloc_nodes(5);
    }

    fn execute(&mut self) {
        let va = self.chip.pins[2].value;
        let vb = self.chip.pins[3].value;
        let vc = self.chip.pins[4].value;
        self.chip.pins[0].value = (va ^ vb) ^ vc;
        self.chip.pins[1].value = (va && vb) || (va && vc) || (vb && vc);
    }
}

impl CircuitElm for FullAdderElm {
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
        ElmKind::FullAdder
    }
    fn dump_type(&self) -> u32 {
        196
    }

    fn post_count(&self) -> usize {
        5
    }
    fn voltage_source_count(&self) -> usize {
        2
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

    fn stamp(&mut self, cx: &mut Cx) {
        self.chip.stamp(cx, &self.b.nodes);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.chip.update_input_values(&self.b.volts);
        self.execute();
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
        let volts = self.b.volts.clone();
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &volts, hl);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.chip.get_info("Full Adder", &self.b.volts, arr);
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
