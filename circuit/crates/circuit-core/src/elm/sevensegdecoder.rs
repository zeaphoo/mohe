//! SevenSegDecoderElm, port of SevenSegDecoderElm.java (dump type 197).

use std::any::Any;

use super::chip::{apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

// segment patterns for digits 0-9 and A-F (Java symbols table)
const SYMBOLS: [[bool; 7]; 16] = [
    [true, true, true, true, true, true, false],   // 0
    [false, true, true, false, false, false, false], // 1
    [true, true, false, true, true, false, true],  // 2
    [true, true, true, true, false, false, true],  // 3
    [false, true, true, false, false, true, true], // 4
    [true, false, true, true, false, true, true],  // 5
    [true, false, true, true, true, true, true],   // 6
    [true, true, true, false, false, false, false], // 7
    [true, true, true, true, true, true, true],    // 8
    [true, true, true, false, false, true, true],  // 9
    [true, true, true, false, true, true, true],   // A
    [false, false, true, true, true, true, true],  // B
    [true, false, false, true, true, true, false], // C
    [false, true, true, true, true, false, true],  // D
    [true, false, false, true, true, true, true],  // E
    [true, false, false, false, true, true, true], // F
];

pub struct SevenSegDecoderElm {
    pub b: ElmBase,
    pub chip: ChipElm,
}

impl SevenSegDecoderElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = SevenSegDecoderElm {
            b: ElmBase::new(x, y, 0, 11),
            chip: ChipElm::new(),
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
        let mut e = SevenSegDecoderElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 11),
            chip: ChipElm::new(),
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 3;
        self.chip.size_y = 7;
        let mut pins = vec![ChipPin::new(0, SIDE_W, ""); 11];
        pins[7] = ChipPin::new(0, SIDE_W, "I3");
        pins[8] = ChipPin::new(1, SIDE_W, "I2");
        pins[9] = ChipPin::new(2, SIDE_W, "I1");
        pins[10] = ChipPin::new(3, SIDE_W, "I0");
        let labels = ["a", "b", "c", "d", "e", "f", "g"];
        for i in 0..7 {
            let mut p = ChipPin::new(i, SIDE_E, labels[i as usize]);
            p.output = true;
            pins[i as usize] = p;
        }
        self.chip.pins = pins;
    }

    fn execute(&mut self) {
        let mut input = 0usize;
        if self.chip.pins[7].value {
            input += 8;
        }
        if self.chip.pins[8].value {
            input += 4;
        }
        if self.chip.pins[9].value {
            input += 2;
        }
        if self.chip.pins[10].value {
            input += 1;
        }
        for i in 0..7 {
            self.chip.pins[i].value = SYMBOLS[input][i];
        }
    }
}

impl CircuitElm for SevenSegDecoderElm {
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
        ElmKind::SevenSegDecoder
    }
    fn dump_type(&self) -> u32 {
        197
    }
    fn dump_extra(&self) -> String {
        self.chip.dump_chip(&self.b.volts, false)
    }

    fn post_count(&self) -> usize {
        11
    }
    fn voltage_source_count(&self) -> usize {
        7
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
            .get_info("Seven Segment LED Decoder", &self.b.volts, arr);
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
