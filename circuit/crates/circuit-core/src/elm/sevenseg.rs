//! SevenSegElm, port of SevenSegElm.java (dump type 157).

use std::any::Any;

use super::chip::{
    apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_S, SIDE_W,
};
use super::diode::Diode;
use super::models::DiodeModel;
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point2, Grid, Pt};

pub const ES_NONE: i32 = 0;
pub const ES_DP: i32 = 1;
pub const ES_COLON: i32 = 2;

// x1, y1, x2, y2 for each segment (Java display7/display14/display16)
const DISPLAY7: [i32; 28] = [
    0, 0, 2, 0, 2, 0, 2, 1, 2, 1, 2, 2, 0, 2, 2, 2, 0, 1, 0, 2, 0, 0, 0, 1, 0, 1, 2, 1,
];
const DISPLAY16: [i32; 64] = [
    0, 0, 1, 0, 1, 0, 2, 0, 2, 0, 2, 1, 2, 1, 2, 2, 2, 2, 1, 2, 1, 2, 0, 2, 0, 2, 0, 1, 0, 1, 0,
    0, 0, 0, 1, 1, 1, 0, 1, 1, 2, 0, 1, 1, 1, 1, 2, 1, 1, 1, 2, 2, 1, 1, 1, 2, 1, 1, 0, 2, 0, 1,
    1, 1,
];
const DISPLAY14: [i32; 56] = [
    0, 0, 2, 0, 2, 0, 2, 1, 2, 1, 2, 2, 2, 2, 0, 2, 0, 2, 0, 1, 0, 1, 0, 0, 0, 0, 1, 1, 1, 0, 1,
    1, 2, 0, 1, 1, 1, 1, 2, 1, 1, 1, 2, 2, 1, 1, 1, 2, 1, 1, 0, 2, 0, 1, 1, 1,
];

pub struct SevenSegElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    // base segment count not including decimal point or colon
    pub base_segment_count: i32,
    // segment count including decimal point or colon
    pub segment_count: i32,
    pub extra_segment: i32,
    pub pin_count: i32,
    pub common_pin: i32,
    // 1 = common cathode, -1 = common anode, 0 = no diodes
    pub diode_direction: i32,
    diodes: Vec<Diode>,
}

impl SevenSegElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = SevenSegElm {
            b: ElmBase::new(x, y, 0, 0),
            chip: ChipElm::new(),
            base_segment_count: 0,
            segment_count: 0,
            extra_segment: ES_NONE,
            pin_count: 0,
            common_pin: -1,
            diode_direction: 0,
            diodes: Vec::new(),
        };
        e.b.no_diagonal = true;
        e.chip.set_size(2);
        e.set_defaults();
        e.set_pin_count();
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
        let mut e = SevenSegElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 0),
            chip: ChipElm::new(),
            base_segment_count: 0,
            segment_count: 0,
            extra_segment: ES_NONE,
            pin_count: 0,
            common_pin: -1,
            diode_direction: 0,
            diodes: Vec::new(),
        };
        e.b.no_diagonal = true;
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.set_defaults();
        // Java try/catch: tokens assigned sequentially until one fails
        if let Some(v) = toks.next_i32() {
            e.base_segment_count = v;
        }
        if let Some(v) = toks.next_i32() {
            e.extra_segment = v;
        }
        if let Some(v) = toks.next_i32() {
            e.diode_direction = v;
        }
        e.set_pin_count();
        e
    }

    fn set_defaults(&mut self) {
        self.base_segment_count = 7;
        self.segment_count = 7;
        self.diode_direction = 0;
    }

    fn setup_pins(&mut self) {
        if self.pin_count == 0 {
            return;
        }
        let segment_pins_on_left = (self.base_segment_count + 1) / 2;
        self.chip.size_y = segment_pins_on_left;
        if self.base_segment_count == 7 {
            self.chip.size_x = 4;
            if self.pin_count > 7 {
                self.chip.size_x = 5;
            }
        } else {
            self.chip.size_x = 5;
        }
        // make room for common/dp/colon pins
        if self.pin_count > self.chip.size_y * 2 {
            self.chip.size_y += 1;
        }
        let mut pins = Vec::new();
        for i in 0..segment_pins_on_left {
            pins.push(ChipPin::new(
                i,
                SIDE_W,
                &format!("{}", (b'a' + i as u8) as char),
            ));
        }
        // retain backward compatibility pin layout for old 7-segment setup
        let backward = self.segment_count == 7
            && self.diode_direction == 0
            && self.extra_segment == ES_NONE;
        let mut s = if backward { 1 } else { 0 };
        let mut i = segment_pins_on_left;
        while i < self.segment_count {
            let side = if backward { SIDE_S } else { SIDE_E };
            pins.push(ChipPin::new(
                s,
                side,
                &format!("{}", (b'a' + i as u8) as char),
            ));
            s += 1;
            i += 1;
        }
        if self.extra_segment == ES_DP {
            pins[(self.segment_count - 1) as usize].text = "dp".to_string();
        }
        if self.common_pin > 0 {
            let mut side = SIDE_E;
            if self.segment_count != 7 {
                side = SIDE_W;
                s = segment_pins_on_left;
            }
            let label = if self.diode_direction == 1 { "gnd" } else { "Vcc" };
            pins.push(ChipPin::new(s, side, label));
        }
        self.chip.pins = pins;
    }

    fn set_pin_count(&mut self) {
        self.segment_count = self.base_segment_count;
        if self.extra_segment > 0 {
            self.segment_count += 1;
        }
        if self.diode_direction == 0 {
            self.pin_count = self.segment_count;
            self.common_pin = -1;
        } else {
            self.pin_count = self.segment_count + 1;
            self.common_pin = self.pin_count - 1;
        }
        let n = self.pin_count as usize;
        self.b.alloc_nodes(n);
        self.setup_pins();
        self.set_points();
    }

    // Java setColor for segment p
    fn set_seg_color(&self, g: &mut DrawCtx, p: usize) {
        if self.diode_direction == 0 {
            let c = if self.chip.pins[p].value {
                Color::RED
            } else if g.printable {
                Color::WHITE
            } else {
                Color::new(30, 0, 0)
            };
            g.g.set_color(c);
            return;
        }
        // 10mA current = max brightness
        let mut w = -(self.diode_direction as f64) * self.chip.pins[p].current / 0.01;
        if w > 0.0 {
            w = 255.0 * (1.0 + 0.2 * w.ln());
        }
        if w > 255.0 {
            w = 255.0;
        }
        if w < 30.0 {
            w = 30.0;
        }
        g.g.set_color(Color::new(w as u8, 0, 0));
    }
}

// Java drawSegment: filled hexagon along the segment line
fn draw_segment(g: &mut DrawCtx, p1: Pt, p2: Pt) {
    let dn = distance(p1, p2);
    if dn == 0.0 {
        return;
    }
    let (p3, p4) = interp_point2(p1, p2, 5.0 / dn, 5.0);
    let (p5, p6) = interp_point2(p1, p2, 1.0 - 5.0 / dn, 5.0);
    g.g.fill_polygon(&[p1, p3, p5, p2, p6, p4]);
}

fn draw_decimal(g: &mut DrawCtx, x: i32, y: i32) {
    let sp = 7;
    g.g.fill_polygon(&[
        Pt::new(x, y - sp),
        Pt::new(x - sp, y),
        Pt::new(x, y + sp),
        Pt::new(x + sp, y),
    ]);
}

impl CircuitElm for SevenSegElm {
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
        ElmKind::SevenSeg
    }
    fn dump_type(&self) -> u32 {
        157
    }
    fn dump_extra(&self) -> String {
        let mut s = self.chip.dump_chip(&self.b.volts, false);
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&format!(
            "{} {} {}",
            self.base_segment_count, self.extra_segment, self.diode_direction
        ));
        s
    }

    fn non_linear(&self) -> bool {
        self.diode_direction != 0
    }
    fn post_count(&self) -> usize {
        self.pin_count as usize
    }
    fn voltage_source_count(&self) -> usize {
        0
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

    fn calculate_current(&mut self) {
        if self.diode_direction == 0 {
            for p in self.chip.pins.iter_mut() {
                p.current = 0.0;
            }
            return;
        }
        let cp = self.common_pin as usize;
        let volts = self.b.volts.clone();
        self.chip.pins[cp].current = 0.0;
        for i in 0..self.segment_count as usize {
            let vd = self.diode_direction as f64 * (volts[i] - volts[cp]);
            let cur = -(self.diode_direction as f64) * self.diodes[i].calculate_current(vd);
            self.chip.pins[i].current = cur;
            self.chip.pins[cp].current -= cur;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.chip.stamp(cx, &self.b.nodes);
        if self.diode_direction == 0 {
            return;
        }
        self.diodes.clear();
        // built-in "default-led" model
        let model = DiodeModel::new(93.2e-12, 0.042, 3.73, 0.0);
        let cp = self.common_pin as usize;
        for i in 0..self.segment_count as usize {
            let mut d = Diode::new();
            d.setup(&model);
            if self.diode_direction == 1 {
                d.stamp(cx, self.b.nodes[i], self.b.nodes[cp]);
            } else {
                d.stamp(cx, self.b.nodes[cp], self.b.nodes[i]);
            }
            self.diodes.push(d);
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.chip.update_input_values(&self.b.volts);
        if self.diode_direction == 0 {
            return;
        }
        let cp = self.common_pin as usize;
        let volts = self.b.volts.clone();
        for i in 0..self.segment_count as usize {
            let vd = self.diode_direction as f64 * (volts[i] - volts[cp]);
            self.diodes[i].do_step(cx, vd);
        }
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        // stop for huge currents that make simulator act weird
        if self.common_pin > 0
            && self.chip.pins[self.common_pin as usize].current.abs() > 1e12
        {
            cx.stop("max current exceeded");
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
        // Java drawChip ends with drawPosts, before the segments
        self.draw_posts(g);
        let mut spx = self.chip.cspc * 2;
        // make room for dp/colon
        if self.extra_segment != ES_NONE {
            spx = (spx as f64 * 0.9) as i32;
        }
        if self.chip.size_y <= 4 {
            spx /= 2;
        }
        let spy = spx * 2;
        let xl = self.b.x + self.chip.cspc + self.chip.size_x * self.chip.cspc - spx;
        let yl = self.b.y - self.chip.cspc + self.chip.size_y * self.chip.cspc - spy;
        let disp: &[i32] = if self.base_segment_count == 7 {
            &DISPLAY7
        } else if self.base_segment_count == 14 {
            &DISPLAY14
        } else {
            &DISPLAY16
        };
        for step in 0..2 {
            for i in 0..self.segment_count as usize {
                let i4 = i * 4;
                // draw diagonal lines in first pass, so the other lines overlap
                let diag = disp[i4] != disp[i4 + 2] && disp[i4 + 1] != disp[i4 + 3];
                if diag != (step == 0) {
                    continue;
                }
                self.set_seg_color(g, i);
                draw_segment(
                    g,
                    Pt::new(xl + disp[i4] * spx, yl + disp[i4 + 1] * spy),
                    Pt::new(xl + disp[i4 + 2] * spx, yl + disp[i4 + 3] * spy),
                );
            }
        }
        if self.extra_segment == ES_DP {
            self.set_seg_color(g, self.base_segment_count as usize);
            let dist = ((spx as f64 * 1.5).max(spx as f64 + 12.0)) as i32;
            draw_decimal(g, xl + spx + dist, yl + spy * 2);
        }
        if self.extra_segment == ES_COLON {
            self.set_seg_color(g, self.base_segment_count as usize);
            let dist = ((spx as f64 * 1.5).max(spx as f64 + 14.0)) as i32;
            draw_decimal(g, xl + spx + dist, yl + (spy as f64 * 0.5) as i32);
            draw_decimal(g, xl + spx + dist, yl + (spy as f64 * 1.5) as i32);
        }
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        let name = format!("{}-segment display", self.segment_count);
        self.chip.get_info(&name, &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::choice(
                "Segments",
                vec![
                    "7 Segment".to_string(),
                    "14 Segment".to_string(),
                    "16 Segment".to_string(),
                ],
                if self.base_segment_count == 7 {
                    0
                } else if self.base_segment_count == 14 {
                    1
                } else {
                    2
                },
            ))
        } else if n == 3 {
            Some(EditInfo::choice(
                "Extra Segment",
                vec![
                    "None".to_string(),
                    "Decimal Point".to_string(),
                    "Colon".to_string(),
                ],
                self.extra_segment as usize,
            ))
        } else if n == 4 {
            Some(EditInfo::choice(
                "Diodes",
                vec![
                    "Common Cathode".to_string(),
                    "Common Anode".to_string(),
                    "None (logic inputs)".to_string(),
                ],
                if self.diode_direction == 1 {
                    0
                } else if self.diode_direction == -1 {
                    1
                } else {
                    2
                },
            ))
        } else {
            flip_edit_info(n, self.b.flags)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 2 {
            if let EditValue::Choice(ix) = v {
                self.base_segment_count = if *ix == 0 {
                    7
                } else if *ix == 1 {
                    14
                } else {
                    16
                };
                self.set_pin_count();
            }
        } else if n == 3 {
            if let EditValue::Choice(ix) = v {
                self.extra_segment = *ix as i32;
                self.set_pin_count();
            }
        } else if n == 4 {
            if let EditValue::Choice(ix) = v {
                self.diode_direction = if *ix == 0 { 1 } else if *ix == 1 { -1 } else { 0 };
                self.set_pin_count();
            }
        } else if apply_flip(&mut self.b.flags, n, v) {
            self.set_points();
        }
        false
    }
}
