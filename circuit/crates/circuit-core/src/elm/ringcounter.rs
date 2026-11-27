//! RingCounterElm, port of RingCounterElm.java (dump type 163).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_N, SIDE_S, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub const FLAG_CLOCK_INHIBIT: u32 = 2;

pub struct RingCounterElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    just_loaded: bool,
    clock_inhibit: i32,
}

impl RingCounterElm {
    pub fn has_clock_inhibit(&self) -> bool {
        self.b.flags & FLAG_CLOCK_INHIBIT != 0 && self.chip.bits >= 3
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut e = RingCounterElm {
            // Java: new ring counters default to clock inhibit enabled
            b: ElmBase::new(x, y, FLAG_CLOCK_INHIBIT, 12),
            chip: ChipElm::new(),
            just_loaded: false,
            clock_inhibit: -1,
        };
        // Java ChipElm ctor: ring counters default to 10 bits
        e.chip.bits = 10;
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
        let bits = toks.next_i32().unwrap_or(10);
        let has_ci = f & FLAG_CLOCK_INHIBIT != 0 && bits >= 3;
        let n = bits as usize + 2 + has_ci as usize;
        let mut e = RingCounterElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, n),
            chip: ChipElm::new(),
            just_loaded: true,
            clock_inhibit: -1,
        };
        e.chip.bits = bits;
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        let bits = self.chip.bits;
        self.chip.size_x = if bits > 2 { bits } else { 2 };
        self.chip.size_y = 2;
        let mut pins = Vec::new();
        let mut p0 = ChipPin::new(1, SIDE_W, "");
        p0.clock = true;
        pins.push(p0);
        let mut p1 = ChipPin::new(self.chip.size_x - 1, SIDE_S, "R");
        p1.bubble = true;
        pins.push(p1);
        for i in 0..bits {
            let mut p = ChipPin::new(i, SIDE_N, &format!("Q{}", i));
            p.output = true;
            p.state = true;
            pins.push(p);
        }
        if self.has_clock_inhibit() {
            self.clock_inhibit = pins.len() as i32;
            let mut p = ChipPin::new(1, SIDE_S, "CE");
            p.line_over = true;
            pins.push(p);
        } else {
            self.clock_inhibit = -1;
        }
        self.chip.pins = pins;
        let n = self.post_count();
        self.b.alloc_nodes(n);
    }

    fn execute(&mut self) {
        let bits = self.chip.bits;
        // if we just loaded then volts[] is likely all zeroes which might
        // force a reset, so defer execution until the next iteration
        if self.just_loaded {
            self.just_loaded = false;
            return;
        }
        let mut running = true;
        if self.has_clock_inhibit() && self.chip.pins[self.clock_inhibit as usize].value {
            running = false;
        }
        if self.chip.pins[0].value && !self.chip.last_clock && running {
            let mut i = 0;
            while i < bits {
                if self.chip.pins[(i + 2) as usize].value {
                    break;
                }
                i += 1;
            }
            if i < bits {
                self.chip.pins[(i + 2) as usize].value = false;
                i += 1;
            }
            i %= bits;
            self.chip.pins[(i + 2) as usize].value = true;
        }
        if !self.chip.pins[1].value {
            for i in 1..bits {
                self.chip.pins[(i + 2) as usize].value = false;
            }
            self.chip.pins[2].value = true;
        }
        self.chip.last_clock = self.chip.pins[0].value;
    }
}

impl CircuitElm for RingCounterElm {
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
        ElmKind::RingCounter
    }
    fn dump_type(&self) -> u32 {
        163
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, true)
    }

    fn post_count(&self) -> usize {
        self.chip.bits as usize + 2 + self.has_clock_inhibit() as usize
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
        self.chip.get_info("ring counter", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n < 2 {
            flip_edit_info(n, self.b.flags)
        } else if n == 2 {
            Some(EditInfo::value("# of Bits", self.chip.bits as f64))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n < 2 {
            if apply_flip(&mut self.b.flags, n, v) {
                self.set_points();
            }
        } else if n == 2 {
            if let EditValue::Num(x) = v {
                if *x >= 2.0 {
                    self.chip.bits = *x as i32;
                    self.setup_pins();
                    self.set_points();
                }
            }
        }
        false
    }
}
