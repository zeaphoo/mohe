//! TimerElm (555), port of TimerElm.java (dump type 165).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_N, SIDE_S,
    SIDE_W,
};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub const FLAG_RESET: u32 = 2;
pub const FLAG_GROUND: u32 = 4;

const N_DIS: usize = 0;
const N_TRIG: usize = 1;
const N_THRES: usize = 2;
const N_VIN: usize = 3;
const N_CTL: usize = 4;
const N_OUT: usize = 5;
const N_RST: usize = 6;
const N_GND: usize = 7;

pub struct TimerElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    ground: usize,
    out: bool,
}

impl TimerElm {
    pub fn new(x: i32, y: i32) -> Self {
        // Java getDefaultFlags: FLAG_RESET | FLAG_GROUND
        let flags = FLAG_RESET | FLAG_GROUND;
        let mut e = TimerElm {
            b: ElmBase::new(x, y, flags, 8),
            chip: ChipElm::new(),
            ground: 0,
            out: false,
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
        let mut e = TimerElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 8),
            chip: ChipElm::new(),
            ground: 0,
            out: false,
        };
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        let n = e.post_count();
        e.b.alloc_nodes(n);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 3;
        self.chip.size_y = 5;
        let mut pins = vec![ChipPin::new(0, SIDE_W, ""); 8];
        pins[N_DIS] = ChipPin::new(1, SIDE_W, "dis");
        let mut p = ChipPin::new(3, SIDE_W, "tr");
        p.line_over = true;
        pins[N_TRIG] = p;
        pins[N_THRES] = ChipPin::new(4, SIDE_W, "th");
        pins[N_VIN] = ChipPin::new(1, SIDE_N, "Vin");
        pins[N_CTL] = ChipPin::new(1, SIDE_S, "ctl");
        let mut p = ChipPin::new(2, SIDE_E, "out");
        p.state = true;
        pins[N_OUT] = p;
        pins[N_RST] = ChipPin::new(1, SIDE_E, "rst");
        pins[N_GND] = ChipPin::new(2, SIDE_S, "gnd");
        self.chip.pins = pins;
    }

    pub fn has_ground_pin(&self) -> bool {
        self.b.flags & FLAG_GROUND != 0
    }
    pub fn has_reset(&self) -> bool {
        self.b.flags & FLAG_RESET != 0 || self.has_ground_pin()
    }
}

impl CircuitElm for TimerElm {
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
        ElmKind::Timer
    }
    fn dump_type(&self) -> u32 {
        165
    }
    fn default_flags(&self) -> u32 {
        FLAG_RESET | FLAG_GROUND
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, false)
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        if self.has_ground_pin() {
            8
        } else if self.has_reset() {
            7
        } else {
            6
        }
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

    fn reset(&mut self) {
        self.chip.reset(&mut self.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.ground = if self.has_ground_pin() { self.b.nodes[N_GND] } else { 0 };
        // stamp voltage divider to put ctl pin at 2/3 V
        cx.stamp_resistor(self.b.nodes[N_VIN], self.b.nodes[N_CTL], 5000.0);
        cx.stamp_resistor(self.b.nodes[N_CTL], self.ground, 10000.0);
        // discharge, output, and Vin pins change in doStep()
        cx.stamp_non_linear(self.b.nodes[N_DIS]);
        cx.stamp_non_linear(self.b.nodes[N_OUT]);
        cx.stamp_non_linear(self.b.nodes[N_VIN]);
        if self.has_ground_pin() {
            cx.stamp_non_linear(self.b.nodes[N_GND]);
        }
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        self.out = self.b.volts[N_OUT] > self.b.volts[N_VIN] / 2.0;
        // check comparators
        if self.b.volts[N_THRES] > self.b.volts[N_CTL] {
            self.out = false;
        }
        // trigger overrides threshold
        if self.b.volts[N_CTL] / 2.0 > self.b.volts[N_TRIG] {
            self.out = true;
        }
        let ground_volts = if self.has_ground_pin() { self.b.volts[N_GND] } else { 0.0 };
        // reset overrides trigger
        if self.has_reset() && self.b.volts[N_RST] < 0.7 + ground_volts {
            self.out = false;
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        // if output is low, discharge pin 0.  we use a small
        // resistor because it's easier, and sometimes people tie
        // the discharge pin to the trigger and threshold pins.
        if !self.out {
            cx.stamp_resistor(self.b.nodes[N_DIS], self.ground, 10.0);
        }
        // if output is high, connect Vin to output with a small resistor.
        // Otherwise connect output to ground.
        cx.stamp_resistor(
            if self.out { self.b.nodes[N_VIN] } else { self.ground },
            self.b.nodes[N_OUT],
            1.0,
        );
    }

    fn calculate_current(&mut self) {
        // need current for V, discharge, control, ground; output current is
        // calculated for us, and other pins have no current.
        let v = &self.b.volts;
        self.chip.pins[N_VIN].current = (v[N_CTL] - v[N_VIN]) / 5000.0;
        let ground_volts = if self.has_ground_pin() { v[N_GND] } else { 0.0 };
        self.chip.pins[N_CTL].current =
            -(v[N_CTL] - ground_volts) / 10000.0 - self.chip.pins[N_VIN].current;
        self.chip.pins[N_DIS].current = if !self.out {
            -(v[N_DIS] - ground_volts) / 10.0
        } else {
            0.0
        };
        self.chip.pins[N_OUT].current =
            -(v[N_OUT] - if self.out { v[N_VIN] } else { ground_volts });
        if self.out {
            self.chip.pins[N_VIN].current -= self.chip.pins[N_OUT].current;
        }
        if self.has_ground_pin() {
            self.chip.pins[N_GND].current = (v[N_CTL] - ground_volts) / 10000.0;
            if !self.out {
                self.chip.pins[N_GND].current +=
                    (v[N_DIS] - ground_volts) / 10.0 + (v[N_OUT] - ground_volts);
            }
        }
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
        self.chip.get_info("555 Timer", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::checkbox("Ground Pin", self.has_ground_pin()))
        } else {
            flip_edit_info(n, self.b.flags)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 2 {
            if let EditValue::Bool(cb) = v {
                if *cb {
                    self.b.flags |= FLAG_GROUND;
                } else {
                    self.b.flags &= !FLAG_GROUND;
                }
                let n = self.post_count();
                self.b.alloc_nodes(n);
                self.set_points();
            }
        } else if apply_flip(&mut self.b.flags, n, v) {
            self.set_points();
        }
        false
    }
}
