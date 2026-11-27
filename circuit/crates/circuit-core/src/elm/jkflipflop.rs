//! JKFlipFlopElm, port of JKFlipFlopElm.java (dump type 156).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub const FLAG_RESET: u32 = 2;
pub const FLAG_POSITIVE_EDGE: u32 = 4;

pub struct JKFlipFlopElm {
    pub b: ElmBase,
    pub chip: ChipElm,
}

impl JKFlipFlopElm {
    pub fn has_reset(&self) -> bool {
        self.b.flags & FLAG_RESET != 0
    }
    pub fn positive_edge_triggered(&self) -> bool {
        self.b.flags & FLAG_POSITIVE_EDGE != 0
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut e = JKFlipFlopElm {
            b: ElmBase::new(x, y, 0, 5),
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
        let n = 5 + (f & FLAG_RESET != 0) as usize;
        let mut e = JKFlipFlopElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, n),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e.chip.pins[4].value = !e.chip.pins[3].value;
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 3;
        let positive = self.positive_edge_triggered();
        let mut pins = Vec::new();
        pins.push(ChipPin::new(0, SIDE_W, "J"));
        let mut p1 = ChipPin::new(1, SIDE_W, "");
        p1.clock = true;
        p1.bubble = !positive;
        pins.push(p1);
        pins.push(ChipPin::new(2, SIDE_W, "K"));
        let mut p3 = ChipPin::new(0, SIDE_E, "Q");
        p3.output = true;
        p3.state = true;
        pins.push(p3);
        let mut p4 = ChipPin::new(2, SIDE_E, "Q");
        p4.output = true;
        p4.line_over = true;
        pins.push(p4);
        if self.has_reset() {
            pins.push(ChipPin::new(1, SIDE_E, "R"));
        }
        self.chip.pins = pins;
    }

    fn execute(&mut self) {
        let transition = if self.positive_edge_triggered() {
            self.chip.pins[1].value && !self.chip.last_clock
        } else {
            !self.chip.pins[1].value && self.chip.last_clock
        };
        if transition {
            let mut q = self.chip.pins[3].value;
            if self.chip.pins[0].value {
                if self.chip.pins[2].value {
                    q = !q;
                } else {
                    q = true;
                }
            } else if self.chip.pins[2].value {
                q = false;
            }
            self.chip.pins[3].value = q;
            self.chip.pins[4].value = !q;
        }
        self.chip.last_clock = self.chip.pins[1].value;

        if self.has_reset() && self.chip.pins[5].value {
            self.chip.pins[3].value = false;
            self.chip.pins[4].value = true;
        }
    }
}

impl CircuitElm for JKFlipFlopElm {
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
        ElmKind::JKFlipFlop
    }
    fn dump_type(&self) -> u32 {
        156
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, false)
    }

    fn post_count(&self) -> usize {
        5 + self.has_reset() as usize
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
        self.chip.get_info("JK flip-flop", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::checkbox("Reset Pin", self.has_reset()))
        } else if n == 3 {
            Some(EditInfo::checkbox(
                "Positive Edge Triggered",
                self.positive_edge_triggered(),
            ))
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
                    self.b.flags &= !FLAG_RESET;
                }
                self.setup_pins();
                let pc = self.post_count();
                self.b.alloc_nodes(pc);
                self.set_points();
            }
        } else if n == 3 {
            if let EditValue::Bool(cb) = v {
                if *cb {
                    self.b.flags |= FLAG_POSITIVE_EDGE;
                } else {
                    self.b.flags &= !FLAG_POSITIVE_EDGE;
                }
                self.chip.pins[1].bubble = !self.positive_edge_triggered();
            }
        } else if apply_flip(&mut self.b.flags, n, v) {
            self.set_points();
        }
        false
    }
}
