//! LatchElm, port of LatchElm.java (dump type 168).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub const FLAG_STATE: u32 = 2;

pub struct LatchElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    pub load_pin: usize,
    last_load: bool,
}

impl LatchElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = LatchElm {
            // Java ctor sets flags = FLAG_STATE so output state gets saved
            b: ElmBase::new(x, y, FLAG_STATE, 9),
            chip: ChipElm::new(),
            load_pin: 8,
            last_load: false,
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
        let mut e = LatchElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, bits as usize * 2 + 1),
            chip: ChipElm::new(),
            load_pin: bits as usize * 2,
            last_load: false,
        };
        e.chip.bits = bits;
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        // add FLAG_STATE to old latches so their state gets saved
        if f & FLAG_STATE == 0 {
            e.b.flags |= FLAG_STATE;
            e.setup_pins();
        }
        e
    }

    fn setup_pins(&mut self) {
        let bits = self.chip.bits;
        let has_state = self.b.flags & FLAG_STATE != 0;
        self.chip.size_x = 2;
        self.chip.size_y = bits + 1;
        let mut pins = Vec::new();
        for i in 0..bits {
            pins.push(ChipPin::new(bits - 1 - i, SIDE_W, &format!("I{}", i)));
        }
        for i in 0..bits {
            let mut p = ChipPin::new(bits - 1 - i, SIDE_E, "O");
            p.output = true;
            p.state = has_state;
            pins.push(p);
        }
        self.load_pin = (bits * 2) as usize;
        pins.push(ChipPin::new(bits, SIDE_W, "Ld"));
        self.chip.pins = pins;
        let n = self.post_count();
        self.b.alloc_nodes(n);
    }

    fn execute(&mut self) {
        let bits = self.chip.bits;
        if self.chip.pins[self.load_pin].value && !self.last_load {
            for i in 0..bits as usize {
                let v = self.chip.pins[i].value;
                self.chip.pins[i + bits as usize].value = v;
            }
        }
        self.last_load = self.chip.pins[self.load_pin].value;
    }
}

impl CircuitElm for LatchElm {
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
        ElmKind::Latch
    }
    fn dump_type(&self) -> u32 {
        168
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, true)
    }

    fn post_count(&self) -> usize {
        self.chip.bits as usize * 2 + 1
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
        self.chip.get_info("Latch", &self.b.volts, arr);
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
