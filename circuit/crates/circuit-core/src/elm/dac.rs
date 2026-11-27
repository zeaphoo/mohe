//! DACRealElm, port of DACElm.java (dump type 166).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct DACRealElm {
    pub b: ElmBase,
    pub chip: ChipElm,
}

impl DACRealElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = DACRealElm {
            b: ElmBase::new(x, y, 0, 6),
            chip: ChipElm::new(),
        };
        // Java ChipElm ctor: bits = 4 for non-ring-counter chips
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
        let mut e = DACRealElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, bits as usize + 2),
            chip: ChipElm::new(),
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
        self.chip.size_x = 2;
        self.chip.size_y = if bits > 2 { bits } else { 2 };
        let mut pins = Vec::new();
        for i in 0..bits {
            pins.push(ChipPin::new(bits - 1 - i, SIDE_W, &format!("D{}", i)));
        }
        let mut o = ChipPin::new(0, SIDE_E, "O");
        o.output = true;
        pins.push(o);
        pins.push(ChipPin::new(self.chip.size_y - 1, SIDE_E, "V+"));
        self.chip.pins = pins;
        let n = self.post_count();
        self.b.alloc_nodes(n);
    }
}

impl CircuitElm for DACRealElm {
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
        ElmKind::Dac
    }
    fn dump_type(&self) -> u32 {
        166
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, true)
    }

    fn post_count(&self) -> usize {
        self.chip.bits as usize + 2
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

    fn stamp(&mut self, cx: &mut Cx) {
        self.chip.stamp(cx, &self.b.nodes);
    }
    // Java DACElm.doStep replaces ChipElm.doStep entirely
    fn do_step(&mut self, cx: &mut Cx) {
        let bits = self.chip.bits;
        let mut ival = 0i32;
        for i in 0..bits as usize {
            if self.b.volts[i] > 2.5 {
                ival |= 1 << i;
            }
        }
        let ivalmax = (1 << bits) - 1;
        let b = bits as usize;
        let v = ival as f64 * self.b.volts[b + 1] / ivalmax as f64;
        let vs = self.chip.pins[b].volt_source;
        let n = self.b.nodes[b];
        cx.update_voltage_source(0, n, vs, v);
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
        self.chip.get_info("DAC", &self.b.volts, arr);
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
