//! OpAmpElm, port of OpAmpElm.java.

use super::{
    draw_thick_line, draw_thick_polygon, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm,
};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point2, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub const FLAG_SWAP: u32 = 1;
pub const FLAG_SMALL: u32 = 2;
pub const FLAG_LOWGAIN: u32 = 4;
pub const FLAG_GAIN: u32 = 8;

pub struct OpAmpElm {
    pub b: ElmBase,
    opsize: i32,
    opheight: f64,
    opwidth: f64,
    pub max_out: f64,
    pub min_out: f64,
    pub gain: f64,
    pub gbw: f64, // retained for file format; unused
    lastvd: f64,
    in1p: (Pt, Pt),
    in2p: (Pt, Pt),
    textp: (Pt, Pt),
    triangle: Vec<Pt>,
    plus_font_size: f64,
}

impl OpAmpElm {
    pub fn new(x: i32, y: i32, small: bool) -> Self {
        let mut e = OpAmpElm {
            b: ElmBase::new(x, y, FLAG_GAIN, 3),
            opsize: 2,
            opheight: 16.0,
            opwidth: 26.0,
            max_out: 15.0,
            min_out: -15.0,
            gain: 100000.0,
            gbw: 1e6,
            lastvd: 0.0,
            in1p: (Pt::new(0, 0), Pt::new(0, 0)),
            in2p: (Pt::new(0, 0), Pt::new(0, 0)),
            textp: (Pt::new(0, 0), Pt::new(0, 0)),
            triangle: Vec::new(),
            plus_font_size: 14.0,
        };
        e.b.no_diagonal = true;
        e.set_size(if small { 1 } else { 2 });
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
        let mut e = OpAmpElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 3),
            opsize: 2,
            opheight: 16.0,
            opwidth: 26.0,
            max_out: toks.next_f64().unwrap_or(15.0),
            min_out: -15.0,
            gain: 100000.0,
            gbw: 1e6,
            lastvd: 0.0,
            in1p: (Pt::new(0, 0), Pt::new(0, 0)),
            in2p: (Pt::new(0, 0), Pt::new(0, 0)),
            textp: (Pt::new(0, 0), Pt::new(0, 0)),
            triangle: Vec::new(),
            plus_font_size: 14.0,
        };
        e.min_out = toks.next_f64().unwrap_or(-15.0);
        e.gbw = toks.next_f64().unwrap_or(1e6);
        if let Some(v0) = toks.next_f64() {
            e.b.volts[0] = v0;
        }
        if let Some(v1) = toks.next_f64() {
            e.b.volts[1] = v1;
        }
        if let Some(g) = toks.next_f64() {
            e.gain = g;
        }
        e.b.no_diagonal = true;
        e.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.set_gain();
        e
    }

    fn set_gain(&mut self) {
        if self.b.flags & FLAG_GAIN != 0 {
            return;
        }
        // gain of 100000 breaks e-amp-dfdx.txt; 1000 broke amp-schmitt.txt
        self.gain = if self.b.flags & FLAG_LOWGAIN != 0 {
            1000.0
        } else {
            100000.0
        };
    }

    fn set_size(&mut self, s: i32) {
        self.opsize = s;
        self.opheight = 8.0 * s as f64;
        self.opwidth = 13.0 * s as f64;
        self.b.flags = (self.b.flags & !FLAG_SMALL) | if s == 1 { FLAG_SMALL } else { 0 };
    }
}

impl CircuitElm for OpAmpElm {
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
        ElmKind::OpAmp
    }
    fn dump_type(&self) -> u32 {
        b'a' as u32
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            crate::dump::fmt_f64(self.max_out),
            crate::dump::fmt_f64(self.min_out),
            crate::dump::fmt_f64(self.gbw),
            crate::dump::fmt_f64(self.b.volts[0]),
            crate::dump::fmt_f64(self.b.volts[1]),
            crate::dump::fmt_f64(self.gain)
        )
    }
    fn default_flags(&self) -> u32 {
        FLAG_GAIN
    }
    // Java dump() does flags |= FLAG_GAIN before writing
    fn dump_flags(&self) -> u32 {
        self.b.flags | FLAG_GAIN
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        3
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        // no current path through the inputs; only indirect path via output to ground
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        n1 == 2
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[2] - self.b.volts[1]
    }
    fn get_power(&self) -> f64 {
        self.b.volts[2] * self.b.current
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 2 {
            -self.b.current
        } else {
            0.0
        }
    }

    fn reset(&mut self) {
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
        self.lastvd = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let vn = cx.vs_row(self.b.volt_source);
        cx.stamp_non_linear(vn);
        cx.stamp_matrix(self.b.nodes[2], vn, 1.0);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let vd = self.b.volts[1] - self.b.volts[0];
        if (self.lastvd - vd).abs() > 0.1 {
            cx.converged = false;
        } else if self.b.volts[2] > self.max_out + 0.1 || self.b.volts[2] < self.min_out - 0.1 {
            cx.converged = false;
        }
        let mut x = 0.0;
        let vn = cx.vs_row(self.b.volt_source);
        let dx;
        if vd >= self.max_out / self.gain && (self.lastvd >= 0.0 || cx.getrand(4) == 1) {
            dx = 1e-4;
            x = self.max_out - dx * self.max_out / self.gain;
        } else if vd <= self.min_out / self.gain && (self.lastvd <= 0.0 || cx.getrand(4) == 1) {
            dx = 1e-4;
            x = self.min_out - dx * self.min_out / self.gain;
        } else {
            dx = self.gain;
        }
        // newton-raphson
        cx.stamp_matrix(vn, self.b.nodes[0], dx);
        cx.stamp_matrix(vn, self.b.nodes[1], -dx);
        cx.stamp_matrix(vn, self.b.nodes[2], 1.0);
        cx.stamp_right_side(vn, x);
        self.lastvd = vd;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let mut ww = self.opwidth;
        if ww > self.b.dn / 2.0 {
            ww = (self.b.dn / 2.0) as i32 as f64;
        }
        self.b.calc_leads(ww * 2.0);
        let mut hs = self.opheight * self.b.dsign as f64;
        if self.b.flags & FLAG_SWAP != 0 {
            hs = -hs;
        }
        let (p1, p2) = (self.b.point1, self.b.point2);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        (self.in1p.0, self.in2p.0) = interp_point2(p1, p2, 0.0, hs);
        (self.in1p.1, self.in2p.1) = interp_point2(l1, l2, 0.0, hs);
        (self.textp.0, self.textp.1) = interp_point2(l1, l2, 0.2, hs);
        let (t0, t1) = interp_point2(l1, l2, 0.0, hs * 2.0);
        self.triangle = vec![t0, t1, l2];
        self.plus_font_size = if self.opsize == 2 { 14.0 } else { 10.0 };
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.in1p.0
        } else if n == 1 {
            self.in2p.0
        } else {
            self.b.point2
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, self.opheight * 2.0);
        self.set_voltage_color(g, self.b.volts[0]);
        draw_thick_line(g, self.in1p.0, self.in1p.1);
        self.set_voltage_color(g, self.b.volts[1]);
        draw_thick_line(g, self.in2p.0, self.in2p.1);
        self.set_voltage_color(g, self.b.volts[2]);
        draw_thick_line(g, self.b.lead2, p2);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            Color::LIGHT_GRAY
        });
        self.set_power_color(g);
        let tri = self.triangle.clone();
        draw_thick_polygon(g, &tri);
        let (t0, t1) = self.textp;
        let sz = self.plus_font_size;
        g.g.set_color(g.white_color());
        let wm = g.g.text_width("-", sz);
        g.g.text("-", t0.x as f64 - wm / 2.0, (t0.y - 2) as f64, sz);
        let wp = g.g.text_width("+", sz);
        g.g.text("+", t1.x as f64 - wp / 2.0, t1.y as f64, sz);
        self.update_dot_count(g);
        let cc = self.b.cur_count;
        self.draw_dots(g, p2, self.b.lead2, cc);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("op-amp".to_string());
        arr.push(format!("V+ = {}", get_voltage_text(self.b.volts[1])));
        arr.push(format!("V- = {}", get_voltage_text(self.b.volts[0])));
        // voltage can go slightly outside range to aid convergence; hide that
        let vo = self.b.volts[2].min(self.max_out).max(self.min_out);
        arr.push(format!("Vout = {}", get_voltage_text(vo)));
        arr.push(format!("Iout = {}", get_current_text(-self.b.current)));
        arr.push(format!(
            "range = {} to {}",
            get_voltage_text(self.min_out),
            get_voltage_text(self.max_out)
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("Max Output (V)", self.max_out))
        } else if n == 1 {
            Some(EditInfo::value("Min Output (V)", self.min_out))
        } else if n == 2 {
            Some(EditInfo::value("Gain", self.gain))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                self.max_out = *x;
            }
        } else if n == 1 {
            if let EditValue::Num(x) = v {
                self.min_out = *x;
            }
        } else if n == 2 {
            if let EditValue::Num(x) = v {
                if *x > 0.0 {
                    self.gain = *x;
                }
            }
        }
        false
    }
}
