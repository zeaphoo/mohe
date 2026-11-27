//! PhaseCompElm, port of PhaseCompElm.java (dump type 161).

use std::any::Any;

use super::chip::{apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct PhaseCompElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    ff1: bool,
    ff2: bool,
}

impl PhaseCompElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = PhaseCompElm {
            b: ElmBase::new(x, y, 0, 3),
            chip: ChipElm::new(),
            ff1: false,
            ff2: false,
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
        let mut e = PhaseCompElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 3),
            chip: ChipElm::new(),
            ff1: false,
            ff2: false,
        };
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 2;
        let p0 = ChipPin::new(0, SIDE_W, "I1");
        let p1 = ChipPin::new(1, SIDE_W, "I2");
        let mut p2 = ChipPin::new(0, SIDE_E, "O");
        p2.output = true;
        self.chip.pins = vec![p0, p1, p2];
    }
}

impl CircuitElm for PhaseCompElm {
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
        ElmKind::PhaseComp
    }
    fn dump_type(&self) -> u32 {
        161
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, false)
    }

    fn non_linear(&self) -> bool {
        true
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
        // Java ChipElm.reset does not touch ff1/ff2
        self.chip.reset(&mut self.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let vn = cx.node_count + self.chip.pins[2].volt_source;
        cx.stamp_non_linear(vn);
        cx.stamp_non_linear(0);
        cx.stamp_non_linear(self.b.nodes[2]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let v1 = self.b.volts[0] > 2.5;
        let v2 = self.b.volts[1] > 2.5;
        if v1 && !self.chip.pins[0].value {
            self.ff1 = true;
        }
        if v2 && !self.chip.pins[1].value {
            self.ff2 = true;
        }
        if self.ff1 && self.ff2 {
            self.ff1 = false;
            self.ff2 = false;
        }
        let out = if self.ff1 { 5.0 } else if self.ff2 { 0.0 } else { -1.0 };
        if out != -1.0 {
            cx.stamp_voltage_source(0, self.b.nodes[2], self.chip.pins[2].volt_source, out);
        } else {
            // tie current through output pin to 0
            let vn = cx.node_count + self.chip.pins[2].volt_source;
            cx.stamp_matrix(vn, vn, 1.0);
        }
        self.chip.pins[0].value = v1;
        self.chip.pins[1].value = v2;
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
        self.chip.get_info("phase comparator", &self.b.volts, arr);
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
