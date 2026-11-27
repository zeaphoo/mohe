//! SeqGenElm, port of SeqGenElm.java (dump type 188).

use std::any::Any;

use super::chip::{chip_drag, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct SeqGenElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    data: i32,
    position: i32,
    oneshot: bool,
    lastchangetime: f64,
    clockstate: bool,
}

impl SeqGenElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = SeqGenElm {
            b: ElmBase::new(x, y, 0, 2),
            chip: ChipElm::new(),
            data: 0,
            position: 0,
            oneshot: false,
            lastchangetime: 0.0,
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
        let mut e = SeqGenElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            chip: ChipElm::new(),
            data: 0,
            position: 0,
            oneshot: false,
            lastchangetime: 0.0,
            clockstate: false,
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e.data = toks.next_i32().unwrap_or(0);
        if toks.has_more() {
            // Java new Boolean(tok): true only for "true" (case-insensitive)
            let os = toks.next_str().unwrap_or_default();
            e.oneshot = os.eq_ignore_ascii_case("true");
            e.position = 8;
        }
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = 2;
        let mut p0 = ChipPin::new(0, SIDE_W, "");
        p0.clock = true;
        let mut p1 = ChipPin::new(1, SIDE_E, "Q");
        p1.output = true;
        self.chip.pins = vec![p0, p1];
        self.b.alloc_nodes(2);
    }

    fn get_next_bit(&mut self) {
        self.chip.pins[1].value = ((self.data >> self.position) & 1) != 0;
        self.position += 1;
    }

    fn execute(&mut self, t: f64) {
        if self.oneshot && t - self.lastchangetime > 0.005 {
            if self.position <= 8 {
                self.get_next_bit();
            }
            self.lastchangetime = t;
        }
        if self.chip.pins[0].value && !self.clockstate {
            self.clockstate = true;
            if self.oneshot {
                self.position = 0;
            } else {
                self.get_next_bit();
                if self.position >= 8 {
                    self.position = 0;
                }
            }
        }
        if !self.chip.pins[0].value {
            self.clockstate = false;
        }
    }
}

impl CircuitElm for SeqGenElm {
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
        ElmKind::SeqGen
    }
    fn dump_type(&self) -> u32 {
        188
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", self.data, self.oneshot)
    }

    fn post_count(&self) -> usize {
        2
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
        self.chip.get_info("Sequence generator", &self.b.volts, arr);
    }

    // Java SeqGenElm.getEditInfo overrides ChipElm entirely (no flip edits)
    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n < 8 {
            Some(EditInfo::checkbox(
                &format!("Bit {} set", n),
                self.data & (1 << n) != 0,
            ))
        } else if n == 8 {
            Some(EditInfo::checkbox("One shot", self.oneshot))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n < 8 {
            if let EditValue::Bool(on) = v {
                if *on {
                    self.data |= 1 << n;
                } else {
                    self.data &= !(1 << n);
                }
                self.set_points();
            }
        } else if n == 8 {
            if let EditValue::Bool(on) = v {
                if *on {
                    self.oneshot = true;
                    self.position = 8;
                } else {
                    self.position = 0;
                    self.oneshot = false;
                }
            }
        }
        false
    }
}
