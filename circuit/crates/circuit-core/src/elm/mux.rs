//! MultiplexerElm / DeMultiplexerElm, ports of MultiplexerElm.java (dump
//! type 184) and DeMultiplexerElm.java (dump type 185).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_S, SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct MultiplexerElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    pub select_bit_count: i32,
    pub output_count: i32,
}

impl MultiplexerElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = MultiplexerElm {
            b: ElmBase::new(x, y, 0, 7),
            chip: ChipElm::new(),
            select_bit_count: 2,
            output_count: 4,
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
        let mut e = MultiplexerElm {
            // Java: ChipElm ctor runs setupPins with selectBitCount still 0
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            chip: ChipElm::new(),
            select_bit_count: 0,
            output_count: 1,
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e.select_bit_count = 2;
        if let Some(n) = toks.next_i32() {
            e.select_bit_count = n;
        }
        e.setup_pins();
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = self.select_bit_count + 1;
        self.output_count = 1 << self.select_bit_count;
        self.chip.size_y = self.output_count + 1;
        let mut pins = Vec::new();
        for i in 0..self.output_count {
            pins.push(ChipPin::new(i, SIDE_W, &format!("I{}", i)));
        }
        let mut n = self.output_count;
        for i in 0..self.select_bit_count {
            pins.push(ChipPin::new(i + 1, SIDE_S, &format!("S{}", i)));
            n += 1;
        }
        let mut p = ChipPin::new(0, SIDE_E, "Q");
        p.output = true;
        pins.push(p);
        let _ = n;
        self.chip.pins = pins;
        let pc = self.post_count();
        self.b.alloc_nodes(pc);
    }

    fn execute(&mut self) {
        let mut selected = 0usize;
        for i in 0..self.select_bit_count as usize {
            if self.chip.pins[self.output_count as usize + i].value {
                selected |= 1 << i;
            }
        }
        let v = self.chip.pins[selected].value;
        self.chip.pins[(self.output_count + self.select_bit_count) as usize].value = v;
    }
}

impl CircuitElm for MultiplexerElm {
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
        ElmKind::Multiplexer
    }
    fn dump_type(&self) -> u32 {
        184
    }
    fn dump_extra(&self) -> String {
        let mut s = self.chip.dump_chip(&self.b.volts, false);
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&format!("{}", self.select_bit_count));
        s
    }

    fn post_count(&self) -> usize {
        (self.output_count + self.select_bit_count + 1) as usize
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
        self.chip.get_info("Multiplexer", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::value(
                "# of Select Bits",
                self.select_bit_count as f64,
            ))
        } else {
            flip_edit_info(n, self.b.flags)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 2 {
            if let EditValue::Num(x) = v {
                if *x >= 1.0 && *x <= 6.0 {
                    self.select_bit_count = *x as i32;
                    self.setup_pins();
                    self.set_points();
                }
            }
        } else if apply_flip(&mut self.b.flags, n, v) {
            self.set_points();
        }
        false
    }
}

pub struct DeMultiplexerElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    pub select_bit_count: i32,
    pub output_count: i32,
    pub q_pin: usize,
}

impl DeMultiplexerElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = DeMultiplexerElm {
            b: ElmBase::new(x, y, 0, 7),
            chip: ChipElm::new(),
            select_bit_count: 0,
            output_count: 1,
            q_pin: 0,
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
        let mut e = DeMultiplexerElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 7),
            chip: ChipElm::new(),
            select_bit_count: 0,
            output_count: 1,
            q_pin: 0,
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        // Java try/catch around parse + setupPins + setPoints
        if let Some(n) = toks.next_i32() {
            e.select_bit_count = n;
            e.setup_pins();
            e.set_points();
        }
        e
    }

    fn setup_pins(&mut self) {
        if self.select_bit_count == 0 {
            self.select_bit_count = 2;
        }
        self.output_count = 1 << self.select_bit_count;
        self.chip.size_x = 1 + self.select_bit_count;
        self.chip.size_y = 1 + self.output_count;
        let mut pins = Vec::new();
        for i in 0..self.output_count {
            let mut p = ChipPin::new(i, SIDE_E, &format!("Q{}", i));
            p.output = true;
            pins.push(p);
        }
        for i in 0..self.select_bit_count {
            pins.push(ChipPin::new(i, SIDE_S, &format!("S{}", i)));
        }
        self.q_pin = (self.output_count + self.select_bit_count) as usize;
        pins.push(ChipPin::new(0, SIDE_W, "Q"));
        self.chip.pins = pins;
        let pc = self.post_count();
        self.b.alloc_nodes(pc);
    }

    fn execute(&mut self) {
        let mut val = 0usize;
        for i in 0..self.select_bit_count as usize {
            if self.chip.pins[i + self.output_count as usize].value {
                val |= 1 << i;
            }
        }
        for i in 0..self.output_count as usize {
            self.chip.pins[i].value = false;
        }
        let v = self.chip.pins[self.q_pin].value;
        self.chip.pins[val].value = v;
    }
}

impl CircuitElm for DeMultiplexerElm {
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
        ElmKind::DeMultiplexer
    }
    fn dump_type(&self) -> u32 {
        185
    }
    fn dump_extra(&self) -> String {
        let mut s = self.chip.dump_chip(&self.b.volts, false);
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&format!("{}", self.select_bit_count));
        s
    }

    fn post_count(&self) -> usize {
        self.q_pin + 1
    }
    fn voltage_source_count(&self) -> usize {
        self.output_count as usize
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
        self.chip.get_info("demultiplexer", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n < 2 {
            flip_edit_info(n, self.b.flags)
        } else if n == 2 {
            Some(EditInfo::value(
                "# of Select Bits",
                self.select_bit_count as f64,
            ))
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
                if *x >= 1.0 && *x <= 6.0 {
                    self.select_bit_count = *x as i32;
                    self.setup_pins();
                    self.set_points();
                }
            }
        }
        false
    }
}
