//! GateElm and the five basic gates, port of GateElm.java + And/Nand/Or/Nor/XorGateElm.java.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::{
    draw_thick_circle, draw_thick_line, draw_thick_polygon, EditInfo, EditValue, ElmBase,
    ElmKind, CircuitElm,
};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point, interp_point2, interp_point_off, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub const FLAG_SMALL: u32 = 1;
pub const FLAG_SCHMITT: u32 = 2;

// Java statics: copy defaults from last gate edited
static LAST_HIGH_VOLTAGE: AtomicU64 = AtomicU64::new(0); // f64 bits, 0 = unset (5.0)
static LAST_SCHMITT: AtomicBool = AtomicBool::new(false);

fn last_high_voltage() -> f64 {
    let bits = LAST_HIGH_VOLTAGE.load(Ordering::Relaxed);
    if bits == 0 {
        5.0
    } else {
        f64::from_bits(bits)
    }
}

fn set_last_high_voltage(v: f64) {
    LAST_HIGH_VOLTAGE.store(v.to_bits(), Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GateKind {
    And,
    Nand,
    Or,
    Nor,
    Xor,
}

pub struct GateElm {
    pub b: ElmBase,
    kind: GateKind,
    pub input_count: usize,
    last_output: bool,
    pub high_voltage: f64,
    gsize: i32,
    gwidth: i32,
    gwidth2: i32,
    gheight: i32,
    hs2: i32,
    ww: i32,
    in_posts: Vec<Pt>,
    in_gates: Vec<Pt>,
    input_states: Vec<bool>,
    gate_poly: Vec<Pt>,
    euro_poly: Vec<Pt>,
    schmitt_poly: Option<Vec<Pt>>,
    pcircle: Pt,
    line_points: Option<Vec<Pt>>,
    oscillation_count: i32,
}

impl GateElm {
    pub fn new(x: i32, y: i32, kind: GateKind, small: bool) -> Self {
        let mut flags = 0;
        if LAST_SCHMITT.load(Ordering::Relaxed) {
            flags |= FLAG_SCHMITT;
        }
        let mut e = GateElm {
            b: ElmBase::new(x, y, flags, 3),
            kind,
            input_count: 2,
            last_output: false,
            high_voltage: last_high_voltage(),
            gsize: 2,
            gwidth: 14,
            gwidth2: 28,
            gheight: 16,
            hs2: 0,
            ww: 0,
            in_posts: Vec::new(),
            in_gates: Vec::new(),
            input_states: Vec::new(),
            gate_poly: Vec::new(),
            euro_poly: Vec::new(),
            schmitt_poly: None,
            pcircle: Pt::new(0, 0),
            line_points: None,
            oscillation_count: 0,
        };
        e.b.no_diagonal = true;
        e.set_size(if small { 1 } else { 2 });
        e
    }

    pub fn from_dump(
        kind: GateKind,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let input_count = toks.next_i32().unwrap_or(2).max(1) as usize;
        let last_output_voltage = toks.next_f64().unwrap_or(0.0);
        let mut high_voltage = 5.0;
        if let Some(hv) = toks.next_f64() {
            high_voltage = hv;
        }
        let mut e = GateElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, input_count + 1),
            kind,
            input_count,
            last_output: last_output_voltage > high_voltage * 0.5,
            high_voltage,
            gsize: 2,
            gwidth: 14,
            gwidth2: 28,
            gheight: 16,
            hs2: 0,
            ww: 0,
            in_posts: Vec::new(),
            in_gates: Vec::new(),
            input_states: Vec::new(),
            gate_poly: Vec::new(),
            euro_poly: Vec::new(),
            schmitt_poly: None,
            pcircle: Pt::new(0, 0),
            line_points: None,
            oscillation_count: 0,
        };
        e.b.no_diagonal = true;
        e.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e
    }

    fn set_size(&mut self, s: i32) {
        self.gsize = s;
        self.gwidth = 7 * s;
        self.gwidth2 = 14 * s;
        self.gheight = 8 * s;
        self.b.flags &= !FLAG_SMALL;
        if s == 1 {
            self.b.flags |= FLAG_SMALL;
        }
    }

    fn is_inverting(&self) -> bool {
        matches!(self.kind, GateKind::Nand | GateKind::Nor)
    }

    fn has_schmitt_inputs(&self) -> bool {
        self.b.flags & FLAG_SCHMITT != 0
    }

    fn gate_name(&self) -> &'static str {
        match self.kind {
            GateKind::And => "AND gate",
            GateKind::Nand => "NAND gate",
            GateKind::Or => "OR gate",
            GateKind::Nor => "NOR gate",
            GateKind::Xor => "XOR gate",
        }
    }

    // Euro-gate label text (Java getGateText)
    fn gate_text(&self) -> &'static str {
        match self.kind {
            GateKind::And => "&",
            GateKind::Or => "\u{2265}1",
            GateKind::Xor => "=1",
            _ => "",
        }
    }

    fn get_input(&mut self, x: usize) -> bool {
        if !self.has_schmitt_inputs() {
            return self.b.volts[x] > self.high_voltage * 0.5;
        }
        let res = self.b.volts[x]
            > self.high_voltage * if self.input_states[x] { 0.35 } else { 0.55 };
        self.input_states[x] = res;
        res
    }

    fn calc_function(&mut self) -> bool {
        let n = self.input_count;
        let mut f = match self.kind {
            GateKind::And | GateKind::Nand => true,
            _ => false,
        };
        for i in 0..n {
            let inp = self.get_input(i);
            match self.kind {
                GateKind::And | GateKind::Nand => f &= inp,
                GateKind::Or | GateKind::Nor => f |= inp,
                GateKind::Xor => f ^= inp,
            }
        }
        f
    }
}

impl CircuitElm for GateElm {
    fn base(&self) -> &ElmBase {
        &self.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        match self.kind {
            GateKind::And => ElmKind::AndGate,
            GateKind::Nand => ElmKind::NandGate,
            GateKind::Or => ElmKind::OrGate,
            GateKind::Nor => ElmKind::NorGate,
            GateKind::Xor => ElmKind::XorGate,
        }
    }
    fn dump_type(&self) -> u32 {
        match self.kind {
            GateKind::And => 150,
            GateKind::Nand => 151,
            GateKind::Or => 152,
            GateKind::Nor => 153,
            GateKind::Xor => 154,
        }
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {}",
            self.input_count,
            crate::dump::fmt_f64(self.b.volts[self.input_count]),
            crate::dump::fmt_f64(self.high_voltage)
        )
    }

    fn post_count(&self) -> usize {
        self.input_count + 1
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        // no current path through the gate inputs, but there is an
        // indirect path through the output to ground.
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        n1 == self.input_count
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == self.input_count {
            self.b.current
        } else {
            0.0
        }
    }

    fn reset(&mut self) {
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_voltage_source_var(0, self.b.nodes[self.input_count], self.b.volt_source);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let mut f = self.calc_function();
        if self.is_inverting() {
            f = !f;
        }

        // detect oscillation (using same strategy as Atanua)
        if self.last_output == !f {
            self.oscillation_count += 1;
            if self.oscillation_count > 50 {
                // output is oscillating too much, randomly leave output the same
                self.oscillation_count = 0;
                if cx.getrand(10) > 5 {
                    f = self.last_output;
                }
            }
        } else {
            self.oscillation_count = 0;
        }

        self.last_output = f;
        let res = if f { self.high_voltage } else { 0.0 };
        cx.update_voltage_source(0, self.b.nodes[self.input_count], self.b.volt_source, res);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let n = self.input_count;
        self.input_states = vec![false; n];
        self.b.alloc_nodes(n + 1);
        let hs = self.gheight as f64;
        let mut ww = self.gwidth2;
        if ww as f64 > self.b.dn / 2.0 {
            ww = (self.b.dn / 2.0) as i32;
        }
        if self.is_inverting() && ww as f64 + 8.0 > self.b.dn / 2.0 {
            ww = (self.b.dn / 2.0 - 8.0) as i32;
        }
        self.ww = ww;
        self.b.calc_leads((ww * 2) as f64);
        self.in_posts = vec![Pt::new(0, 0); n];
        self.in_gates = vec![Pt::new(0, 0); n];
        let mut i0 = -(n as i32 / 2);
        for i in 0..n {
            if i0 == 0 && n % 2 == 0 {
                i0 += 1;
            }
            self.in_posts[i] = interp_point_off(self.b.point1, self.b.point2, 0.0, hs * i0 as f64);
            self.in_gates[i] = interp_point_off(self.b.lead1, self.b.lead2, 0.0, hs * i0 as f64);
            self.b.volts[i] = if self.last_output ^ self.is_inverting() {
                5.0
            } else {
                0.0
            };
            i0 += 1;
        }
        self.hs2 = self.gwidth * (n as i32 / 2 + 1);
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, self.hs2 as f64);

        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let hs2 = self.hs2 as f64;

        // Euro-style rectangle (Java createEuroGatePolygon)
        let (e0, e1) = interp_point2(l1, l2, 0.0, hs2);
        let (e3, e2) = interp_point2(l1, l2, 1.0, hs2);
        self.euro_poly = vec![e0, e1, e2, e3];

        match self.kind {
            GateKind::And | GateKind::Nand => {
                // 0=topleft, 1-10 = top curve, 11 = right, 12-21=bottom curve,
                // 22 = bottom left
                let mut tri = vec![Pt::new(0, 0); 23];
                (tri[0], tri[22]) = interp_point2(l1, l2, 0.0, hs2);
                for i in 0..10 {
                    let a = i as f64 * 0.1;
                    let bv = (1.0 - a * a).sqrt();
                    (tri[i + 1], tri[21 - i]) = interp_point2(l1, l2, 0.5 + a / 2.0, bv * hs2);
                }
                tri[11] = l2;
                self.gate_poly = tri;
                self.line_points = None;
            }
            GateKind::Or | GateKind::Nor | GateKind::Xor => {
                // 0-15 = top curve, 16 = right, 17-32=bottom curve,
                // 33-37 = left curve
                let mut tri = vec![Pt::new(0, 0); 38];
                let is_xor = self.kind == GateKind::Xor;
                let mut lp = if is_xor {
                    Some(vec![Pt::new(0, 0); 5])
                } else {
                    None
                };
                for i in 0..16 {
                    let a = i as f64 / 16.0;
                    let bv = 1.0 - a * a;
                    (tri[i], tri[32 - i]) = interp_point2(l1, l2, 0.5 + a / 2.0, bv * hs2);
                }
                let ww2 = if ww == 0 {
                    self.b.dn * 2.0
                } else {
                    ww as f64 * 2.0
                };
                for i in 0..5 {
                    let a = (i as f64 - 2.0) / 2.0;
                    let bv = 4.0 * (1.0 - a * a) - 2.0;
                    tri[33 + i] = interp_point_off(l1, l2, bv / ww2, a * hs2);
                    if let Some(ref mut lp) = lp {
                        lp[i] = interp_point_off(l1, l2, (bv - 5.0) / ww2, a * hs2);
                    }
                }
                tri[16] = l2;
                self.gate_poly = tri;
                self.line_points = lp;
            }
        }

        if self.is_inverting() {
            self.pcircle = interp_point(p1, p2, 0.5 + (ww as f64 + 4.0) / self.b.dn);
            self.b.lead2 = interp_point(p1, p2, 0.5 + (ww as f64 + 8.0) / self.b.dn);
        }

        if self.has_schmitt_inputs() {
            // port of CircuitElm.getSchmittPolygon(gsize, .47f)
            let ctr = 0.47;
            let shs = 3.0 * self.gsize as f64;
            let h1 = 3.0 * self.gsize as f64;
            let h2 = h1 * 2.0;
            let len = distance(l1, l2);
            self.schmitt_poly = Some(vec![
                interp_point_off(l1, l2, ctr - h2 / len, shs),
                interp_point_off(l1, l2, ctr + h1 / len, shs),
                interp_point_off(l1, l2, ctr + h1 / len, -shs),
                interp_point_off(l1, l2, ctr + h2 / len, -shs),
                interp_point_off(l1, l2, ctr - h1 / len, -shs),
                interp_point_off(l1, l2, ctr - h1 / len, shs),
            ]);
        } else {
            self.schmitt_poly = None;
        }
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == self.input_count {
            self.b.point2
        } else {
            self.in_posts[n]
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        for i in 0..self.input_count {
            self.set_voltage_color(g, self.b.volts[i]);
            draw_thick_line(g, self.in_posts[i], self.in_gates[i]);
        }
        self.set_voltage_color(g, self.b.volts[self.input_count]);
        draw_thick_line(g, self.b.lead2, self.b.point2);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        let poly = if g.euro_gate {
            self.euro_poly.clone()
        } else {
            self.gate_poly.clone()
        };
        draw_thick_polygon(g, &poly);
        if g.euro_gate {
            let center = interp_point(self.b.point1, self.b.point2, 0.5);
            let s = self.gate_text();
            if !s.is_empty() {
                let sz = g.font_size + 2.0;
                let w = g.g.text_width(s, sz);
                g.g.set_color(g.white_color());
                g.g.text(
                    s,
                    center.x as f64 - w / 2.0,
                    (center.y - 6 * self.gsize) as f64 + sz * 0.35,
                    sz,
                );
            }
        }
        if let Some(sp) = self.schmitt_poly.clone() {
            g.g.set_line_width(2.0);
            g.g.polyline(&sp);
            g.g.set_line_width(1.0);
        }
        if let Some(lp) = self.line_points.clone() {
            for i in 0..lp.len() - 1 {
                draw_thick_line(g, lp[i], lp[i + 1]);
            }
        }
        if self.is_inverting() {
            draw_thick_circle(g, self.pcircle.x, self.pcircle.y, 3.0 * 0.98);
        }
        self.update_dot_count(g);
        let cc = self.b.cur_count;
        let (l2, p2) = (self.b.lead2, self.b.point2);
        self.draw_dots(g, l2, p2, cc);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(self.gate_name().to_string());
        arr.push(format!(
            "Vout = {}",
            get_voltage_text(self.b.volts[self.input_count])
        ));
        arr.push(format!("Iout = {}", get_current_text(self.get_current())));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("# of Inputs", self.input_count as f64))
        } else if n == 1 {
            Some(EditInfo::value("High Voltage (V)", self.high_voltage))
        } else if n == 2 {
            Some(EditInfo::checkbox("Schmitt Inputs", self.has_schmitt_inputs()))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                if *x >= 1.0 {
                    self.input_count = *x as usize;
                    self.set_points();
                }
            }
        } else if n == 1 {
            if let EditValue::Num(x) = v {
                self.high_voltage = *x;
                set_last_high_voltage(*x);
            }
        } else if n == 2 {
            if let EditValue::Bool(b) = v {
                if *b {
                    self.b.flags |= FLAG_SCHMITT;
                } else {
                    self.b.flags &= !FLAG_SCHMITT;
                }
                LAST_SCHMITT.store(self.has_schmitt_inputs(), Ordering::Relaxed);
                self.set_points();
            }
        }
        false
    }
}
