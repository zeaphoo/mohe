//! CounterElm, port of CounterElm.java (dump type 164).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, ChipElm, ChipPin, FLAG_FLIP_X, FLAG_FLIP_Y, FLAG_SMALL, SIDE_E, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub const FLAG_UP_DOWN: u32 = 4;

pub struct CounterElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    pub invertreset: bool,
    pub modulus: i32,
}

impl CounterElm {
    pub fn has_up_down(&self) -> bool {
        self.b.flags & FLAG_UP_DOWN != 0
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut e = CounterElm {
            b: ElmBase::new(x, y, 0, 6),
            chip: ChipElm::new(),
            invertreset: false,
            modulus: 0,
        };
        e.chip.bits = 4;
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
        let bits = toks.next_i32().unwrap_or(4);
        let has_up_down = f & FLAG_UP_DOWN != 0;
        let n = bits as usize + 2 + has_up_down as usize;
        let mut e = CounterElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, n),
            chip: ChipElm::new(),
            invertreset: true,
            modulus: 0,
        };
        e.chip.bits = bits;
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        // Java try/catch: both tokens optional
        e.invertreset = true;
        if let Some(ir) = toks.next_str() {
            e.invertreset = ir.eq_ignore_ascii_case("true");
            e.modulus = toks.next_i32().unwrap_or(0);
        }
        e.chip.pins[1].bubble = e.invertreset;
        e
    }

    fn setup_pins(&mut self) {
        let bits = self.chip.bits;
        self.chip.size_x = 2;
        self.chip.size_y = if bits > 2 { bits } else { 2 };
        let mut pins = Vec::new();
        let mut p0 = ChipPin::new(0, SIDE_W, "");
        p0.clock = true;
        pins.push(p0);
        let mut p1 = ChipPin::new(self.chip.size_y - 1, SIDE_W, "R");
        p1.bubble = self.invertreset;
        pins.push(p1);
        for i in 0..bits {
            let mut p = ChipPin::new(i, SIDE_E, &format!("Q{}", bits - i - 1));
            p.output = true;
            p.state = true;
            pins.push(p);
        }
        if self.has_up_down() {
            pins.push(ChipPin::new(self.chip.size_y - 2, SIDE_W, "U/D"));
        }
        self.chip.pins = pins;
        let n = self.post_count();
        self.b.alloc_nodes(n);
    }

    fn execute(&mut self) {
        let bits = self.chip.bits;
        if self.chip.pins[0].value && !self.chip.last_clock {
            // get direction
            let mut dir = 1;
            if self.has_up_down() && self.chip.pins[(bits + 2) as usize].value {
                dir = -1;
            }
            // get current value
            let mut value = 0;
            let last_bit = 2 + bits - 1;
            for i in 0..bits {
                if self.chip.pins[(last_bit - i) as usize].value {
                    value |= 1 << i;
                }
            }
            // update value
            value += dir;
            if self.modulus != 0 {
                value = (value + self.modulus) % self.modulus;
            }
            for i in 0..bits {
                self.chip.pins[(last_bit - i) as usize].value = (value & (1 << i)) != 0;
            }
        }
        if !self.chip.pins[1].value == self.invertreset {
            for i in 0..bits as usize {
                self.chip.pins[i + 2].value = false;
            }
        }
        self.chip.last_clock = self.chip.pins[0].value;
    }
}

impl CircuitElm for CounterElm {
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
        ElmKind::Counter
    }
    fn dump_type(&self) -> u32 {
        164
    }
    fn dump_extra(&self) -> String {
        let mut s = self.chip.dump_chip(&self.b.volts, true);
        s.push_str(&format!(" {} {}", self.invertreset, self.modulus));
        s
    }

    fn post_count(&self) -> usize {
        self.chip.bits as usize + 2 + self.has_up_down() as usize
    }
    fn voltage_source_count(&self) -> usize {
        self.chip.bits as usize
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
        self.chip.get_info("Counter", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::checkbox("Flip X", self.b.flags & FLAG_FLIP_X != 0))
        } else if n == 1 {
            Some(EditInfo::checkbox("Flip Y", self.b.flags & FLAG_FLIP_Y != 0))
        } else if n == 2 {
            Some(EditInfo::checkbox("Invert reset pin", self.invertreset))
        } else if n == 3 {
            Some(EditInfo::value("# of Bits", self.chip.bits as f64))
        } else if n == 4 {
            Some(EditInfo::value("Modulus", self.modulus as f64))
        } else if n == 5 {
            Some(EditInfo::checkbox("Up/Down Pin", self.has_up_down()))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 || n == 1 {
            if apply_flip(&mut self.b.flags, n, v) {
                self.set_points();
            }
        } else if n == 2 {
            if let EditValue::Bool(cb) = v {
                self.invertreset = *cb;
                self.setup_pins();
                self.set_points();
            }
        } else if n == 3 {
            if let EditValue::Num(x) = v {
                if *x >= 3.0 {
                    self.chip.bits = *x as i32;
                    self.setup_pins();
                    self.set_points();
                }
            }
        } else if n == 4 {
            if let EditValue::Num(x) = v {
                self.modulus = *x as i32;
            }
        } else if n == 5 {
            if let EditValue::Bool(cb) = v {
                if *cb {
                    self.b.flags |= FLAG_UP_DOWN;
                } else {
                    self.b.flags &= !FLAG_UP_DOWN;
                }
                self.setup_pins();
                self.set_points();
            }
        }
        false
    }
}
