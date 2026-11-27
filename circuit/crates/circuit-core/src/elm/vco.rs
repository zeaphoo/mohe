//! VCOElm, port of VCOElm.java (dump type 158).

use std::any::Any;

use super::chip::{apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

const C_RESISTANCE: f64 = 1e6;

pub struct VCOElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    c_dir: i32,
}

impl VCOElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = VCOElm {
            b: ElmBase::new(x, y, 0, 6),
            chip: ChipElm::new(),
            c_dir: 0,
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
        let mut e = VCOElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 6),
            chip: ChipElm::new(),
            c_dir: 0,
        };
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 4;
        let p0 = ChipPin::new(0, SIDE_W, "Vi");
        let mut p1 = ChipPin::new(3, SIDE_W, "Vo");
        p1.output = true;
        let p2 = ChipPin::new(0, SIDE_E, "C");
        let p3 = ChipPin::new(1, SIDE_E, "C");
        let mut p4 = ChipPin::new(2, SIDE_E, "R1");
        p4.output = true;
        let mut p5 = ChipPin::new(3, SIDE_E, "R2");
        p5.output = true;
        self.chip.pins = vec![p0, p1, p2, p3, p4, p5];
    }

    // Java computeCurrent: can't do this in calculateCurrent() because it's
    // called before pins[4]/pins[5] currents are available
    fn compute_current(&mut self) {
        let c = self.c_dir as f64 * (self.chip.pins[4].current + self.chip.pins[5].current)
            + (self.b.volts[3] - self.b.volts[2]) / C_RESISTANCE;
        self.chip.pins[2].current = -c;
        self.chip.pins[3].current = c;
        self.chip.pins[0].current = -self.chip.pins[4].current;
    }
}

impl CircuitElm for VCOElm {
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
        ElmKind::Vco
    }
    fn dump_type(&self) -> u32 {
        158
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, false)
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        6
    }
    fn voltage_source_count(&self) -> usize {
        3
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
        // output pin
        cx.stamp_voltage_source_var(0, self.b.nodes[1], self.chip.pins[1].volt_source);
        // attach Vi to R1 pin so its current is proportional to Vi
        cx.stamp_voltage_source(self.b.nodes[0], self.b.nodes[4], self.chip.pins[4].volt_source, 0.0);
        // attach 5V to R2 pin so we get a current going
        cx.stamp_voltage_source(0, self.b.nodes[5], self.chip.pins[5].volt_source, 5.0);
        // put resistor across cap pins to give current somewhere to go
        // in case cap is not connected
        cx.stamp_resistor(self.b.nodes[2], self.b.nodes[3], C_RESISTANCE);
        cx.stamp_non_linear(self.b.nodes[2]);
        cx.stamp_non_linear(self.b.nodes[3]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let vc = self.b.volts[3] - self.b.volts[2];
        let mut vo = self.b.volts[1];
        let mut dir = if vo < 2.5 { 1 } else { -1 };
        // switch direction of current through cap as we oscillate
        if vo < 2.5 && vc > 4.5 {
            vo = 5.0;
            dir = -1;
        }
        if vo > 2.5 && vc < 0.5 {
            vo = 0.0;
            dir = 1;
        }
        // generate output voltage
        cx.update_voltage_source(0, self.b.nodes[1], self.chip.pins[1].volt_source, vo);
        // now we set the current through the cap to be equal to the
        // current through R1 and R2, so we can measure the voltage
        // across the cap
        let cur1 = cx.node_count + self.chip.pins[4].volt_source;
        let cur2 = cx.node_count + self.chip.pins[5].volt_source;
        cx.stamp_matrix(self.b.nodes[2], cur1, dir as f64);
        cx.stamp_matrix(self.b.nodes[2], cur2, dir as f64);
        cx.stamp_matrix(self.b.nodes[3], cur1, -(dir as f64));
        cx.stamp_matrix(self.b.nodes[3], cur2, -(dir as f64));
        self.c_dir = dir;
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
        self.compute_current();
        let volts = self.b.volts.clone();
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &volts, hl);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.chip.get_info("VCO", &self.b.volts, arr);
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
