//! MonostableElm, port of MonostableElm.java (dump type 194).

use std::any::Any;

use super::chip::{apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::fmt_f64;
use crate::geom::{Grid, Pt};

pub struct MonostableElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    // Used to detect rising edge
    prev_input_value: bool,
    pub retriggerable: bool,
    triggered: bool,
    last_rising_edge: f64,
    pub delay: f64,
}

impl MonostableElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = MonostableElm {
            b: ElmBase::new(x, y, 0, 3),
            chip: ChipElm::new(),
            prev_input_value: false,
            retriggerable: false,
            triggered: false,
            last_rising_edge: 0.0,
            delay: 0.01,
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
        let mut e = MonostableElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 3),
            chip: ChipElm::new(),
            prev_input_value: false,
            retriggerable: false,
            triggered: false,
            last_rising_edge: 0.0,
            delay: 0.01,
        };
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        // Java new Boolean(token): "true" (case-insensitive) only
        e.retriggerable = toks
            .next_str()
            .map(|s| s.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        e.delay = toks.next_f64().unwrap_or(0.01);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 2;
        let mut p0 = ChipPin::new(0, SIDE_W, "");
        p0.clock = true;
        let mut p1 = ChipPin::new(0, SIDE_E, "Q");
        p1.output = true;
        let mut p2 = ChipPin::new(1, SIDE_E, "Q");
        p2.output = true;
        p2.line_over = true;
        self.chip.pins = vec![p0, p1, p2];
    }

    fn execute(&mut self, t: f64) {
        if self.chip.pins[0].value
            && self.prev_input_value != self.chip.pins[0].value
            && (self.retriggerable || !self.triggered)
        {
            self.last_rising_edge = t;
            self.chip.pins[1].value = true;
            self.chip.pins[2].value = false;
            self.triggered = true;
        }
        if self.triggered && t > self.last_rising_edge + self.delay {
            self.chip.pins[1].value = false;
            self.chip.pins[2].value = true;
            self.triggered = false;
        }
        self.prev_input_value = self.chip.pins[0].value;
    }
}

impl CircuitElm for MonostableElm {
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
        ElmKind::Monostable
    }
    fn dump_type(&self) -> u32 {
        194
    }
    fn dump_extra(&self) -> String {
        let mut s = self.chip.dump_chip(&self.b.volts, false);
        if !s.is_empty() {
            s.push(' ');
        }
        // Java dumps the boolean literal
        s.push_str(if self.retriggerable { "true" } else { "false" });
        s.push(' ');
        s.push_str(&fmt_f64(self.delay));
        s
    }

    fn post_count(&self) -> usize {
        3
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
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.chip.stamp(cx, &self.b.nodes);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.chip.update_input_values(&self.b.volts);
        let t = cx.t;
        self.execute(t);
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
        self.chip.get_info("Monostable", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            2 => Some(EditInfo::checkbox("Retriggerable", self.retriggerable)),
            3 => Some(EditInfo::value("Period (s)", self.delay)),
            _ => flip_edit_info(n, self.b.flags),
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            2 => {
                if let EditValue::Bool(cb) = v {
                    self.retriggerable = *cb;
                }
            }
            3 => {
                if let EditValue::Num(x) = v {
                    self.delay = *x;
                }
            }
            _ => {
                if apply_flip(&mut self.b.flags, n, v) {
                    self.set_points();
                }
            }
        }
        false
    }
}
