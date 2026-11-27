//! InverterElm, port of InverterElm.java.

use std::sync::atomic::{AtomicU64, Ordering};

use super::{
    draw_thick_circle, draw_thick_polygon, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm,
};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, Pt};
use crate::unitfmt::get_voltage_text;

// Java shares GateElm.lastHighVoltage; gate.rs keeps its static private, so we
// keep a local copy with the same default (5.0) here.
static LAST_HIGH_VOLTAGE: AtomicU64 = AtomicU64::new(0); // f64 bits, 0 = unset

fn last_high_voltage() -> f64 {
    let bits = LAST_HIGH_VOLTAGE.load(Ordering::Relaxed);
    if bits == 0 {
        5.0
    } else {
        f64::from_bits(bits)
    }
}

pub struct InverterElm {
    pub b: ElmBase,
    pub slew_rate: f64, // V/ns
    pub high_voltage: f64,
    last_output_voltage: f64,
    gate_poly: Vec<Pt>,
    euro_poly: Vec<Pt>,
    pcircle: Pt,
    center: Pt,
}

impl InverterElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = InverterElm {
            b: ElmBase::new(x, y, 0, 2),
            slew_rate: 0.5,
            high_voltage: last_high_voltage(),
            last_output_voltage: 0.0,
            gate_poly: Vec::new(),
            euro_poly: Vec::new(),
            pcircle: Pt::new(0, 0),
            center: Pt::new(0, 0),
        };
        e.b.no_diagonal = true;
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
        let mut e = InverterElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            slew_rate: toks.next_f64().unwrap_or(0.5),
            // Java undump default is a fixed 5, not lastHighVoltage
            high_voltage: toks.next_f64().unwrap_or(5.0),
            last_output_voltage: 0.0,
            gate_poly: Vec::new(),
            euro_poly: Vec::new(),
            pcircle: Pt::new(0, 0),
            center: Pt::new(0, 0),
        };
        e.b.no_diagonal = true;
        e
    }
}

impl CircuitElm for InverterElm {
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
        ElmKind::Inverter
    }
    fn dump_type(&self) -> u32 {
        b'I' as u32
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {}",
            crate::dump::fmt_f64(self.slew_rate),
            crate::dump::fmt_f64(self.high_voltage)
        )
    }

    fn voltage_source_count(&self) -> usize {
        1
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        n1 == 1
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 1 {
            self.b.current
        } else {
            0.0
        }
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (n1, vs) = (self.b.nodes[1], self.b.volt_source);
        cx.stamp_voltage_source_var(0, n1, vs);
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        self.last_output_voltage = self.b.volts[1];
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let mut out = if self.b.volts[0] > self.high_voltage * 0.5 {
            0.0
        } else {
            self.high_voltage
        };
        let max_step = self.slew_rate * cx.time_step * 1e9;
        out = out.min(self.last_output_voltage + max_step);
        out = out.max(self.last_output_voltage - max_step);
        let (n1, vs) = (self.b.nodes[1], self.b.volt_source);
        cx.update_voltage_source(0, n1, vs, out);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let hs = 16;
        let mut ww = 16;
        if ww as f64 > self.b.dn / 2.0 {
            ww = (self.b.dn / 2.0) as i32;
        }
        let dn = self.b.dn;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.lead1 = interp_point(p1, p2, 0.5 - ww as f64 / dn);
        self.b.lead2 = interp_point(p1, p2, 0.5 + (ww as f64 + 2.0) / dn);
        self.pcircle = interp_point(p1, p2, 0.5 + (ww as f64 - 2.0) / dn);

        let (l1, l2) = (self.b.lead1, self.b.lead2);
        // Euro-style rectangle (make room for the bubble)
        let le = interp_point(p1, p2, 0.5 + (ww as f64 - 5.0) / dn);
        let (e0, e1) = interp_point2(l1, le, 0.0, hs as f64);
        let (e3, e2) = interp_point2(l1, le, 1.0, hs as f64);
        self.euro_poly = vec![e0, e1, e2, e3];
        self.center = interp_point(l1, le, 0.5);

        // classic triangle
        let (t0, t1) = interp_point2(l1, l2, 0.0, hs as f64);
        let t2 = interp_point(p1, p2, 0.5 + (ww as f64 - 5.0) / dn);
        self.gate_poly = vec![t0, t1, t2];

        self.b.set_bbox_w(p1, p2, hs as f64);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.draw_posts(g);
        self.draw_2_leads(g);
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
            let s = "1";
            let sz = g.font_size;
            let w = g.g.text_width(s, sz);
            g.g.set_color(g.white_color());
            g.g.text(
                s,
                self.center.x as f64 - w / 2.0,
                (self.center.y - 6) as f64 + sz * 0.35,
                sz,
            );
        }
        draw_thick_circle(g, self.pcircle.x, self.pcircle.y, 3.0);
        self.update_dot_count(g);
        let cc = self.b.cur_count;
        let (l2, p2) = (self.b.lead2, self.b.point2);
        self.draw_dots(g, l2, p2, cc);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("inverter".to_string());
        arr.push(format!("Vi = {}", get_voltage_text(self.b.volts[0])));
        arr.push(format!("Vo = {}", get_voltage_text(self.b.volts[1])));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("Slew Rate (V/ns)", self.slew_rate))
        } else if n == 1 {
            Some(EditInfo::value("High Voltage (V)", self.high_voltage))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                self.slew_rate = *x;
            }
        } else if n == 1 {
            if let EditValue::Num(x) = v {
                self.high_voltage = *x;
                LAST_HIGH_VOLTAGE.store(x.to_bits(), Ordering::Relaxed);
            }
        }
        false
    }
}
