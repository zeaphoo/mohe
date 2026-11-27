//! PisoShiftElm / SipoShiftElm, ports of PisoShiftElm.java (dump type 186)
//! and SipoShiftElm.java (dump type 189).

use std::any::Any;

use super::chip::{chip_drag, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_N, SIDE_W};
use super::{ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct PisoShiftElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    data: i32,
    clockstate: bool,
    modestate: bool,
}

impl PisoShiftElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = PisoShiftElm {
            b: ElmBase::new(x, y, 0, 11),
            chip: ChipElm::new(),
            data: 0,
            clockstate: false,
            modestate: false,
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
        let mut e = PisoShiftElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 11),
            chip: ChipElm::new(),
            data: 0,
            clockstate: false,
            modestate: false,
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 10;
        self.chip.size_y = 3;
        let mut pins = Vec::new();
        pins.push(ChipPin::new(1, SIDE_W, "L"));
        let mut p1 = ChipPin::new(2, SIDE_W, "");
        p1.clock = true;
        pins.push(p1);
        pins.push(ChipPin::new(1, SIDE_N, "I7"));
        pins.push(ChipPin::new(2, SIDE_N, "I6"));
        pins.push(ChipPin::new(3, SIDE_N, "I5"));
        pins.push(ChipPin::new(4, SIDE_N, "I4"));
        pins.push(ChipPin::new(5, SIDE_N, "I3"));
        pins.push(ChipPin::new(6, SIDE_N, "I2"));
        pins.push(ChipPin::new(7, SIDE_N, "I1"));
        pins.push(ChipPin::new(8, SIDE_N, "I0"));
        let mut q = ChipPin::new(1, SIDE_E, "Q");
        q.output = true;
        pins.push(q);
        self.chip.pins = pins;
        self.b.alloc_nodes(11);
    }

    fn execute(&mut self) {
        if self.chip.pins[0].value && !self.modestate {
            self.modestate = true;
            self.data = 0;
            if self.chip.pins[2].value {
                self.data += 128;
            }
            if self.chip.pins[3].value {
                self.data += 64;
            }
            if self.chip.pins[4].value {
                self.data += 32;
            }
            if self.chip.pins[5].value {
                self.data += 16;
            }
            if self.chip.pins[6].value {
                self.data += 8;
            }
            if self.chip.pins[7].value {
                self.data += 4;
            }
            if self.chip.pins[8].value {
                self.data += 2;
            }
            if self.chip.pins[9].value {
                self.data += 1;
            }
        } else if self.chip.pins[1].value && !self.clockstate {
            self.clockstate = true;
            self.chip.pins[10].value = (self.data & 1) != 0;
            // Java (byte)(data>>>1); data is 0..255 so a mask suffices
            self.data = (self.data >> 1) & 0xFF;
        }
        if !self.chip.pins[0].value {
            self.modestate = false;
        }
        if !self.chip.pins[1].value {
            self.clockstate = false;
        }
    }
}

impl CircuitElm for PisoShiftElm {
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
        ElmKind::PisoShift
    }
    fn dump_type(&self) -> u32 {
        186
    }

    fn post_count(&self) -> usize {
        11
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
        self.chip
            .get_info("PISO shift register", &self.b.volts, arr);
    }
}

pub struct SipoShiftElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    data: i32,
    clockstate: bool,
}

impl SipoShiftElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = SipoShiftElm {
            b: ElmBase::new(x, y, 0, 10),
            chip: ChipElm::new(),
            data: 0,
            clockstate: false,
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
        let mut e = SipoShiftElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 10),
            chip: ChipElm::new(),
            data: 0,
            clockstate: false,
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 9;
        self.chip.size_y = 3;
        let mut pins = Vec::new();
        pins.push(ChipPin::new(1, SIDE_W, "D"));
        let mut p1 = ChipPin::new(2, SIDE_W, "");
        p1.clock = true;
        pins.push(p1);
        for (pos, name) in [
            (1, "I7"),
            (2, "I6"),
            (3, "I5"),
            (4, "I4"),
            (5, "I3"),
            (6, "I2"),
            (7, "I1"),
            (8, "I0"),
        ] {
            let mut p = ChipPin::new(pos, SIDE_N, name);
            p.output = true;
            pins.push(p);
        }
        self.chip.pins = pins;
        self.b.alloc_nodes(10);
    }

    fn execute(&mut self) {
        if self.chip.pins[1].value && !self.clockstate {
            self.clockstate = true;
            self.data = (self.data >> 1) & 0xFF;
            if self.chip.pins[0].value {
                self.data += 128;
            }
            self.chip.pins[2].value = (self.data & 128) > 0;
            self.chip.pins[3].value = (self.data & 64) > 0;
            self.chip.pins[4].value = (self.data & 32) > 0;
            self.chip.pins[5].value = (self.data & 16) > 0;
            self.chip.pins[6].value = (self.data & 8) > 0;
            self.chip.pins[7].value = (self.data & 4) > 0;
            self.chip.pins[8].value = (self.data & 2) > 0;
            self.chip.pins[9].value = (self.data & 1) > 0;
        }
        if !self.chip.pins[1].value {
            self.clockstate = false;
        }
    }
}

impl CircuitElm for SipoShiftElm {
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
        ElmKind::SipoShift
    }
    fn dump_type(&self) -> u32 {
        189
    }

    fn post_count(&self) -> usize {
        10
    }
    fn voltage_source_count(&self) -> usize {
        8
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
        self.chip
            .get_info("SIPO shift register", &self.b.volts, arr);
    }
}
