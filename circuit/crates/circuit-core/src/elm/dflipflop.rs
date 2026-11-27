//! DFlipFlopElm, port of DFlipFlopElm.java (dump type 155).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub const FLAG_RESET: u32 = 2;
pub const FLAG_SET: u32 = 4;

pub struct DFlipFlopElm {
    pub b: ElmBase,
    pub chip: ChipElm,
}

impl DFlipFlopElm {
    pub fn has_reset(&self) -> bool {
        self.b.flags & FLAG_RESET != 0 || self.has_set()
    }
    pub fn has_set(&self) -> bool {
        self.b.flags & FLAG_SET != 0
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut e = DFlipFlopElm {
            b: ElmBase::new(x, y, 0, 4),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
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
        let has_set = f & FLAG_SET != 0;
        let has_reset = f & FLAG_RESET != 0 || has_set;
        let n = 4 + has_reset as usize + has_set as usize;
        let mut e = DFlipFlopElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, n),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e.chip.pins[2].value = !e.chip.pins[1].value;
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 3;
        let has_set = self.has_set();
        let has_reset = self.has_reset();
        let mut pins = Vec::new();
        pins.push(ChipPin::new(0, SIDE_W, "D"));
        let mut p1 = ChipPin::new(0, SIDE_E, "Q");
        p1.output = true;
        p1.state = true;
        pins.push(p1);
        let mut p2 = ChipPin::new(if has_set { 1 } else { 2 }, SIDE_E, "Q");
        p2.output = true;
        p2.line_over = true;
        pins.push(p2);
        let mut p3 = ChipPin::new(1, SIDE_W, "");
        p3.clock = true;
        pins.push(p3);
        if !has_set {
            if has_reset {
                pins.push(ChipPin::new(2, SIDE_W, "R"));
            }
        } else {
            // Java assigns pins[4]=R (east), pins[5]=S (west)
            pins.push(ChipPin::new(2, SIDE_E, "R"));
            pins.push(ChipPin::new(2, SIDE_W, "S"));
        }
        self.chip.pins = pins;
    }

    fn execute(&mut self) {
        if self.chip.pins[3].value && !self.chip.last_clock {
            let v = self.chip.pins[0].value;
            self.chip.pins[1].value = v;
            self.chip.pins[2].value = !v;
        }
        if self.has_set() && self.chip.pins[5].value {
            self.chip.pins[1].value = true;
            self.chip.pins[2].value = false;
        }
        if self.has_reset() && self.chip.pins[4].value {
            self.chip.pins[1].value = false;
            self.chip.pins[2].value = true;
        }
        self.chip.last_clock = self.chip.pins[3].value;
    }

    fn rebuild_pins(&mut self) {
        self.setup_pins();
        let n = self.post_count();
        self.b.alloc_nodes(n);
        self.set_points();
    }
}

impl CircuitElm for DFlipFlopElm {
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
        ElmKind::DFlipFlop
    }
    fn dump_type(&self) -> u32 {
        155
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, false)
    }

    fn post_count(&self) -> usize {
        4 + self.has_reset() as usize + self.has_set() as usize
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

    fn reset(&mut self) {
        self.chip.reset(&mut self.b.volts);
        self.b.volts[2] = 5.0;
        self.chip.pins[2].value = true;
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
        self.chip.get_info("D flip-flop", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::checkbox("Reset Pin", self.has_reset()))
        } else if n == 3 {
            Some(EditInfo::checkbox("Set Pin", self.has_set()))
        } else {
            flip_edit_info(n, self.b.flags)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 2 {
            if let EditValue::Bool(cb) = v {
                if *cb {
                    self.b.flags |= FLAG_RESET;
                } else {
                    // Java parity: flags &= ~FLAG_RESET | FLAG_SET (equals ~FLAG_RESET)
                    self.b.flags &= (!FLAG_RESET) | FLAG_SET;
                }
                self.rebuild_pins();
            }
        } else if n == 3 {
            if let EditValue::Bool(cb) = v {
                if *cb {
                    self.b.flags |= FLAG_SET;
                } else {
                    self.b.flags &= !FLAG_SET;
                }
                self.rebuild_pins();
            }
        } else if apply_flip(&mut self.b.flags, n, v) {
            self.set_points();
        }
        false
    }
}
