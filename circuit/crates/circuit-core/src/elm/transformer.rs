//! Transformer elements, port of TransformerElm.java, TappedTransformerElm.java,
//! CustomTransformerElm.java.

use super::{
    draw_coil, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm,
    FLAG_BACK_EULER,
};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{escape, fmt_f64, unescape, Toks};
use crate::geom::{interp_point, interp_point_off, Grid, Pt};
use crate::unitfmt::{get_current_text, get_unit_text, get_voltage_text};

const FLAG_REVERSE: u32 = 4;

fn compare_pair(n1: usize, n2: usize, a: usize, b: usize) -> bool {
    (n1 == a && n2 == b) || (n1 == b && n2 == a)
}

pub struct TransformerElm {
    pub b: ElmBase,
    pub inductance: f64,
    pub ratio: f64,
    pub coupling_coef: f64,
    pub polarity: i32,
    pub width: i32,
    pub current: [f64; 2],
    curcount: [f64; 2],
    a1: f64,
    a2: f64,
    a3: f64,
    a4: f64,
    cur_source_value1: f64,
    cur_source_value2: f64,
    pt_ends: [Pt; 4],
    pt_coil: [Pt; 4],
    pt_core: [Pt; 4],
    dots: Option<[Pt; 2]>,
}

impl TransformerElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut b = ElmBase::new(x, y, 0, 4);
        b.no_diagonal = true;
        TransformerElm {
            b,
            inductance: 4.0,
            ratio: 1.0,
            coupling_coef: 0.999,
            polarity: 1,
            width: 32,
            current: [0.0; 2],
            curcount: [0.0; 2],
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            a4: 0.0,
            cur_source_value1: 0.0,
            cur_source_value2: 0.0,
            pt_ends: [Pt::new(0, 0); 4],
            pt_coil: [Pt::new(0, 0); 4],
            pt_core: [Pt::new(0, 0); 4],
            dots: None,
        }
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut Toks) -> Self {
        let mut e = TransformerElm::new(x, y);
        e.width = 32.max((y2 - y).abs());
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 4);
        e.b.no_diagonal = true;
        e.inductance = toks.next_f64().unwrap_or(4.0);
        e.ratio = toks.next_f64().unwrap_or(1.0);
        e.current[0] = toks.next_f64().unwrap_or(0.0);
        e.current[1] = toks.next_f64().unwrap_or(0.0);
        e.coupling_coef = toks.next_f64().unwrap_or(0.999);
        e.polarity = if f & FLAG_REVERSE != 0 { -1 } else { 1 };
        e.set_points();
        e
    }

    fn is_trapezoidal(&self) -> bool {
        self.b.flags & FLAG_BACK_EULER == 0
    }
}

impl CircuitElm for TransformerElm {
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
        ElmKind::Transformer
    }
    fn dump_type(&self) -> u32 {
        b'T' as u32
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {} {}",
            fmt_f64(self.inductance),
            fmt_f64(self.ratio),
            fmt_f64(self.current[0]),
            fmt_f64(self.current[1]),
            fmt_f64(self.coupling_coef)
        )
    }

    fn post_count(&self) -> usize {
        4
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        let xx = grid.snap(xx);
        let mut yy = grid.snap(yy);
        self.width = 32.max((yy - self.b.y).abs());
        if xx == self.b.x {
            yy = self.b.y;
        }
        self.b.x2 = xx;
        self.b.y2 = yy;
        self.set_points();
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.point2.y = self.b.point1.y;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        let dsign = self.b.dsign;
        self.pt_ends[0] = p1;
        self.pt_ends[1] = p2;
        self.pt_ends[2] = interp_point_off(p1, p2, 0.0, -dsign as f64 * self.width as f64);
        self.pt_ends[3] = interp_point_off(p1, p2, 1.0, -dsign as f64 * self.width as f64);
        let ce = 0.5 - 12.0 / dn;
        let cd = 0.5 - 2.0 / dn;
        for i in (0..4).step_by(2) {
            let (e0, e1) = (self.pt_ends[i], self.pt_ends[i + 1]);
            self.pt_coil[i] = interp_point(e0, e1, ce);
            self.pt_coil[i + 1] = interp_point(e0, e1, 1.0 - ce);
            self.pt_core[i] = interp_point(e0, e1, cd);
            self.pt_core[i + 1] = interp_point(e0, e1, 1.0 - cd);
        }
        if self.polarity == -1 {
            let dotp = (7.0 / self.width as f64).abs();
            let d0 = interp_point_off(self.pt_coil[0], self.pt_coil[2], dotp, -7.0 * dsign as f64);
            let d1 = interp_point_off(self.pt_coil[3], self.pt_coil[1], dotp, -7.0 * dsign as f64);
            self.dots = Some([d0, d1]);
            self.pt_ends.swap(1, 3);
            self.pt_coil.swap(1, 3);
        } else {
            self.dots = None;
        }
    }

    fn get_post(&self, n: usize) -> Pt {
        self.pt_ends[n]
    }

    fn reset(&mut self) {
        self.current = [0.0; 2];
        self.b.volts[0] = 0.0;
        self.b.volts[1] = 0.0;
        self.b.volts[2] = 0.0;
        self.b.volts[3] = 0.0;
        self.curcount = [0.0; 2];
        self.cur_source_value1 = 0.0;
        self.cur_source_value2 = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let l1 = self.inductance;
        let l2 = self.inductance * self.ratio * self.ratio;
        let m = self.coupling_coef * (l1 * l2).sqrt();
        let deti = 1.0 / (l1 * l2 - m * m);
        let ts = if self.is_trapezoidal() {
            cx.time_step / 2.0
        } else {
            cx.time_step
        };
        self.a1 = l2 * deti * ts;
        self.a2 = -m * deti * ts;
        self.a3 = -m * deti * ts;
        self.a4 = l1 * deti * ts;
        let n = [self.b.nodes[0], self.b.nodes[1], self.b.nodes[2], self.b.nodes[3]];
        cx.stamp_conductance(n[0], n[2], self.a1);
        cx.stamp_vc_current_source(n[0], n[2], n[1], n[3], self.a2);
        cx.stamp_vc_current_source(n[1], n[3], n[0], n[2], self.a3);
        cx.stamp_conductance(n[1], n[3], self.a4);
        for i in 0..4 {
            cx.stamp_right_side_changes(n[i]);
        }
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        let voltdiff1 = self.b.volts[0] - self.b.volts[2];
        let voltdiff2 = self.b.volts[1] - self.b.volts[3];
        if self.is_trapezoidal() {
            self.cur_source_value1 = voltdiff1 * self.a1 + voltdiff2 * self.a2 + self.current[0];
            self.cur_source_value2 = voltdiff1 * self.a3 + voltdiff2 * self.a4 + self.current[1];
        } else {
            self.cur_source_value1 = self.current[0];
            self.cur_source_value2 = self.current[1];
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let n = [self.b.nodes[0], self.b.nodes[1], self.b.nodes[2], self.b.nodes[3]];
        cx.stamp_current_source(n[0], n[2], self.cur_source_value1);
        cx.stamp_current_source(n[1], n[3], self.cur_source_value2);
    }

    fn calculate_current(&mut self) {
        let voltdiff1 = self.b.volts[0] - self.b.volts[2];
        let voltdiff2 = self.b.volts[1] - self.b.volts[3];
        self.current[0] = voltdiff1 * self.a1 + voltdiff2 * self.a2 + self.cur_source_value1;
        self.current[1] = voltdiff1 * self.a3 + voltdiff2 * self.a4 + self.cur_source_value2;
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        if n < 2 {
            -self.current[n]
        } else {
            self.current[n - 2]
        }
    }

    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        compare_pair(n1, n2, 0, 2) || compare_pair(n1, n2, 1, 3)
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        for i in 0..4 {
            self.set_voltage_color(g, self.b.volts[i]);
            draw_thick_line(g, self.pt_ends[i], self.pt_coil[i]);
        }
        let dsign = self.b.dsign;
        for i in 0..2 {
            let w = self.current[i] * (self.b.volts[i] - self.b.volts[i + 2]);
            self.set_power_color_w(g, w);
            let hs = dsign as f64 * if i == 1 { -6.0 * self.polarity as f64 } else { 6.0 };
            draw_coil(g, hs, self.pt_coil[i], self.pt_coil[i + 2]);
        }
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        for i in 0..2 {
            draw_thick_line(g, self.pt_core[i], self.pt_core[i + 2]);
            if let Some(dots) = self.dots {
                g.g.fill_oval(dots[i].x - 2, dots[i].y - 2, 5, 5);
            }
            let cc = self.update_dot_count_cur(g, self.current[i], self.curcount[i]);
            self.curcount[i] = cc;
        }
        for i in 0..2 {
            let cc = self.curcount[i];
            self.draw_dots(g, self.pt_ends[i], self.pt_coil[i], cc);
            self.draw_dots(g, self.pt_coil[i], self.pt_coil[i + 2], cc);
            self.draw_dots(g, self.pt_ends[i + 2], self.pt_coil[i + 2], -cc);
        }
        self.draw_posts(g);
        let pe = if self.polarity == 1 { 3 } else { 1 };
        let (a, b) = (self.pt_ends[0], self.pt_ends[pe]);
        self.b.set_bbox(a.x, a.y, b.x, b.y);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("transformer".to_string());
        arr.push(format!("L = {}", get_unit_text(self.inductance, "H")));
        arr.push(format!("Ratio = 1:{}", fmt_f64(self.ratio)));
        arr.push(format!(
            "Vd1 = {}",
            get_voltage_text(self.b.volts[0] - self.b.volts[2])
        ));
        arr.push(format!(
            "Vd2 = {}",
            get_voltage_text(self.b.volts[1] - self.b.volts[3])
        ));
        arr.push(format!("I1 = {}", get_current_text(self.current[0])));
        arr.push(format!("I2 = {}", get_current_text(self.current[1])));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Primary Inductance (H)", self.inductance)),
            1 => Some(EditInfo::value("Ratio", self.ratio)),
            2 => Some(EditInfo::value("Coupling Coefficient", self.coupling_coef)),
            3 => Some(EditInfo::checkbox(
                "Trapezoidal Approximation",
                self.is_trapezoidal(),
            )),
            4 => Some(EditInfo::checkbox(
                "Swap Secondary Polarity",
                self.polarity == -1,
            )),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.inductance = *x;
                }
            }
            (1, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.ratio = *x;
                }
            }
            (2, EditValue::Num(x)) => {
                if *x > 0.0 && *x < 1.0 {
                    self.coupling_coef = *x;
                }
            }
            (3, EditValue::Bool(on)) => {
                if *on {
                    self.b.flags &= !FLAG_BACK_EULER;
                } else {
                    self.b.flags |= FLAG_BACK_EULER;
                }
            }
            (4, EditValue::Bool(on)) => {
                self.polarity = if *on { -1 } else { 1 };
                if *on {
                    self.b.flags |= FLAG_REVERSE;
                } else {
                    self.b.flags &= !FLAG_REVERSE;
                }
                self.set_points();
            }
            _ => {}
        }
        false
    }
}

pub struct TappedTransformerElm {
    pub b: ElmBase,
    pub inductance: f64,
    pub ratio: f64,
    pub coupling_coef: f64,
    pub current: [f64; 4],
    curcount: [f64; 4],
    voltdiff: [f64; 3],
    cur_source_value: [f64; 3],
    a: [f64; 9],
    pt_ends: [Pt; 5],
    pt_coil: [Pt; 5],
    pt_core: [Pt; 4],
}

impl TappedTransformerElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut b = ElmBase::new(x, y, 0, 5);
        b.no_diagonal = true;
        TappedTransformerElm {
            b,
            inductance: 4.0,
            ratio: 1.0,
            coupling_coef: 0.99,
            current: [0.0; 4],
            curcount: [0.0; 4],
            voltdiff: [0.0; 3],
            cur_source_value: [0.0; 3],
            a: [0.0; 9],
            pt_ends: [Pt::new(0, 0); 5],
            pt_coil: [Pt::new(0, 0); 5],
            pt_core: [Pt::new(0, 0); 4],
        }
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut Toks) -> Self {
        let mut e = TappedTransformerElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 5);
        e.b.no_diagonal = true;
        e.inductance = toks.next_f64().unwrap_or(4.0);
        e.ratio = toks.next_f64().unwrap_or(1.0);
        e.current[0] = toks.next_f64().unwrap_or(0.0);
        e.current[1] = toks.next_f64().unwrap_or(0.0);
        e.current[2] = toks.next_f64().unwrap_or(0.0);
        e.coupling_coef = toks.next_f64().unwrap_or(0.99);
        e.set_points();
        e
    }

    fn is_trapezoidal(&self) -> bool {
        self.b.flags & FLAG_BACK_EULER == 0
    }
}

impl CircuitElm for TappedTransformerElm {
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
        ElmKind::TappedTransformer
    }
    fn dump_type(&self) -> u32 {
        169
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            fmt_f64(self.inductance),
            fmt_f64(self.ratio),
            fmt_f64(self.current[0]),
            fmt_f64(self.current[1]),
            fmt_f64(self.current[2]),
            fmt_f64(self.coupling_coef)
        )
    }

    fn post_count(&self) -> usize {
        5
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let hs = 32.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        self.pt_ends[0] = p1;
        self.pt_ends[2] = p2;
        self.pt_ends[1] = interp_point_off(p1, p2, 0.0, -hs * 2.0);
        self.pt_ends[3] = interp_point_off(p1, p2, 1.0, -hs);
        self.pt_ends[4] = interp_point_off(p1, p2, 1.0, -hs * 2.0);
        let ce = 0.5 - 12.0 / dn;
        let cd = 0.5 - 2.0 / dn;
        let (e0, e2) = (self.pt_ends[0], self.pt_ends[2]);
        self.pt_coil[0] = interp_point(e0, e2, ce);
        self.pt_coil[1] = interp_point_off(e0, e2, ce, -hs * 2.0);
        self.pt_coil[2] = interp_point(e0, e2, 1.0 - ce);
        self.pt_coil[3] = interp_point_off(e0, e2, 1.0 - ce, -hs);
        self.pt_coil[4] = interp_point_off(e0, e2, 1.0 - ce, -hs * 2.0);
        for i in 0..2 {
            let off = -hs * i as f64 * 2.0;
            self.pt_core[i] = interp_point_off(e0, e2, cd, off);
            self.pt_core[i + 2] = interp_point_off(e0, e2, 1.0 - cd, off);
        }
    }

    fn get_post(&self, n: usize) -> Pt {
        self.pt_ends[n]
    }

    fn reset(&mut self) {
        self.current = [0.0; 4];
        for i in 0..5 {
            self.b.volts[i] = 0.0;
        }
        self.curcount[0] = 0.0;
        self.curcount[1] = 0.0;
        self.curcount[2] = 0.0;
        self.cur_source_value = [0.0; 3];
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let l1 = self.inductance;
        // second winding is split in half, so each part has half the turns;
        // square the 1/2 to divide by 4
        let l2 = self.inductance * self.ratio * self.ratio / 4.0;
        let m1 = self.coupling_coef * (l1 * l2).sqrt();
        // mutual inductance between two halves of the second winding is equal
        // to self-inductance of either half (slightly less because the
        // coupling is not perfect)
        let m2 = self.coupling_coef * l2;
        self.a[0] = l2 + m2;
        self.a[1] = -m1;
        self.a[2] = -m1;
        self.a[3] = -m1;
        self.a[6] = -m1;
        self.a[4] = (l1 * l2 - m1 * m1) / (l2 - m2);
        self.a[8] = self.a[4];
        self.a[5] = (m1 * m1 - l1 * m2) / (l2 - m2);
        self.a[7] = self.a[5];
        let det = l1 * (l2 + m2) - 2.0 * m1 * m1;
        let mult = (if self.is_trapezoidal() {
            cx.time_step / 2.0
        } else {
            cx.time_step
        }) / det;
        for i in 0..9 {
            self.a[i] *= mult;
        }
        let n = [
            self.b.nodes[0],
            self.b.nodes[1],
            self.b.nodes[2],
            self.b.nodes[3],
            self.b.nodes[4],
        ];
        cx.stamp_conductance(n[0], n[1], self.a[0]);
        cx.stamp_vc_current_source(n[0], n[1], n[2], n[3], self.a[1]);
        cx.stamp_vc_current_source(n[0], n[1], n[3], n[4], self.a[2]);
        cx.stamp_vc_current_source(n[2], n[3], n[0], n[1], self.a[3]);
        cx.stamp_conductance(n[2], n[3], self.a[4]);
        cx.stamp_vc_current_source(n[2], n[3], n[3], n[4], self.a[5]);
        cx.stamp_vc_current_source(n[3], n[4], n[0], n[1], self.a[6]);
        cx.stamp_vc_current_source(n[3], n[4], n[2], n[3], self.a[7]);
        cx.stamp_conductance(n[3], n[4], self.a[8]);
        for i in 0..5 {
            cx.stamp_right_side_changes(n[i]);
        }
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        self.voltdiff[0] = self.b.volts[0] - self.b.volts[1];
        self.voltdiff[1] = self.b.volts[2] - self.b.volts[3];
        self.voltdiff[2] = self.b.volts[3] - self.b.volts[4];
        for i in 0..3 {
            self.cur_source_value[i] = self.current[i];
            if self.is_trapezoidal() {
                for j in 0..3 {
                    self.cur_source_value[i] += self.a[i * 3 + j] * self.voltdiff[j];
                }
            }
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let n = [
            self.b.nodes[0],
            self.b.nodes[1],
            self.b.nodes[2],
            self.b.nodes[3],
            self.b.nodes[4],
        ];
        cx.stamp_current_source(n[0], n[1], self.cur_source_value[0]);
        cx.stamp_current_source(n[2], n[3], self.cur_source_value[1]);
        cx.stamp_current_source(n[3], n[4], self.cur_source_value[2]);
    }

    fn calculate_current(&mut self) {
        self.voltdiff[0] = self.b.volts[0] - self.b.volts[1];
        self.voltdiff[1] = self.b.volts[2] - self.b.volts[3];
        self.voltdiff[2] = self.b.volts[3] - self.b.volts[4];
        for i in 0..3 {
            self.current[i] = self.cur_source_value[i];
            for j in 0..3 {
                self.current[i] += self.a[i * 3 + j] * self.voltdiff[j];
            }
        }
        // current of tap wire
        self.current[3] = self.current[1] - self.current[2];
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        match n {
            0 => -self.current[0],
            1 => self.current[0],
            2 => -self.current[1],
            3 => self.current[3],
            _ => self.current[2],
        }
    }

    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        compare_pair(n1, n2, 0, 1)
            || compare_pair(n1, n2, 2, 3)
            || compare_pair(n1, n2, 3, 4)
            || compare_pair(n1, n2, 2, 4)
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        for i in 0..5 {
            self.set_voltage_color(g, self.b.volts[i]);
            draw_thick_line(g, self.pt_ends[i], self.pt_coil[i]);
        }
        for i in 0..4 {
            if i == 1 {
                continue;
            }
            let w = self.current[i] * (self.b.volts[i] - self.b.volts[i + 1]);
            self.set_power_color_w(g, w);
            draw_coil(g, if i > 1 { -6.0 } else { 6.0 }, self.pt_coil[i], self.pt_coil[i + 1]);
        }
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        for i in (0..4).step_by(2) {
            draw_thick_line(g, self.pt_core[i], self.pt_core[i + 1]);
        }
        for i in 0..4 {
            let cc = self.update_dot_count_cur(g, self.current[i], self.curcount[i]);
            self.curcount[i] = cc;
        }
        self.draw_dots(g, self.pt_ends[0], self.pt_coil[0], self.curcount[0]);
        self.draw_dots(g, self.pt_coil[0], self.pt_coil[1], self.curcount[0]);
        self.draw_dots(g, self.pt_coil[1], self.pt_ends[1], self.curcount[0]);
        self.draw_dots(g, self.pt_ends[2], self.pt_coil[2], self.curcount[1]);
        self.draw_dots(g, self.pt_coil[2], self.pt_coil[3], self.curcount[1]);
        self.draw_dots(g, self.pt_coil[3], self.pt_ends[3], self.curcount[3]);
        self.draw_dots(g, self.pt_coil[3], self.pt_coil[4], self.curcount[2]);
        self.draw_dots(g, self.pt_coil[4], self.pt_ends[4], self.curcount[2]);
        self.draw_posts(g);
        let (a, b) = (self.pt_ends[0], self.pt_ends[4]);
        self.b.set_bbox(a.x, a.y, b.x, b.y);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("transformer".to_string());
        arr.push(format!("L = {}", get_unit_text(self.inductance, "H")));
        arr.push(format!("Ratio = {}", fmt_f64(self.ratio)));
        arr.push(format!(
            "Vd1 = {}",
            get_voltage_text(self.b.volts[0] - self.b.volts[2])
        ));
        arr.push(format!(
            "Vd2 = {}",
            get_voltage_text(self.b.volts[1] - self.b.volts[3])
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Primary Inductance (H)", self.inductance)),
            1 => Some(EditInfo::value("Ratio", self.ratio)),
            2 => Some(EditInfo::value("Coupling Coefficient", self.coupling_coef)),
            3 => Some(EditInfo::checkbox(
                "Trapezoidal Approximation",
                self.is_trapezoidal(),
            )),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.inductance = *x;
                }
            }
            // Java parity: the guard checks ratio > 0, not ei.value > 0
            (1, EditValue::Num(x)) => {
                if self.ratio > 0.0 {
                    self.ratio = *x;
                }
            }
            (2, EditValue::Num(x)) => {
                if *x > 0.0 && *x < 1.0 {
                    self.coupling_coef = *x;
                }
            }
            (3, EditValue::Bool(on)) => {
                if *on {
                    self.b.flags &= !FLAG_BACK_EULER;
                } else {
                    self.b.flags |= FLAG_BACK_EULER;
                }
            }
            _ => {}
        }
        false
    }
}

// port of CirSim.invertMatrix (Crout LU factorization with partial pivoting)
fn lu_factor(a: &mut [Vec<f64>], n: usize, ipvt: &mut [usize]) -> bool {
    for i in 0..n {
        let mut row_all_zeros = true;
        for j in 0..n {
            if a[i][j] != 0.0 {
                row_all_zeros = false;
                break;
            }
        }
        if row_all_zeros {
            return false;
        }
    }
    for j in 0..n {
        for i in 0..j {
            let mut q = a[i][j];
            for k in 0..i {
                q -= a[i][k] * a[k][j];
            }
            a[i][j] = q;
        }
        let mut largest = 0.0;
        let mut largest_row = 0usize;
        for i in j..n {
            let mut q = a[i][j];
            for k in 0..j {
                q -= a[i][k] * a[k][j];
            }
            a[i][j] = q;
            let x = q.abs();
            if x >= largest {
                largest = x;
                largest_row = i;
            }
        }
        if j != largest_row {
            for k in 0..n {
                let x = a[largest_row][k];
                a[largest_row][k] = a[j][k];
                a[j][k] = x;
            }
        }
        ipvt[j] = largest_row;
        if a[j][j] == 0.0 {
            a[j][j] = 1e-18;
        }
        if j != n - 1 {
            let mult = 1.0 / a[j][j];
            for i in j + 1..n {
                a[i][j] *= mult;
            }
        }
    }
    true
}

fn lu_solve(a: &[Vec<f64>], n: usize, ipvt: &[usize], b: &mut [f64]) {
    let mut i = 0usize;
    while i < n {
        let row = ipvt[i];
        let swap = b[row];
        b[row] = b[i];
        b[i] = swap;
        if swap != 0.0 {
            break;
        }
        i += 1;
    }
    let bi = i;
    i += 1;
    while i < n {
        let row = ipvt[i];
        let mut tot = b[row];
        b[row] = b[i];
        for j in bi..i {
            tot -= a[i][j] * b[j];
        }
        b[i] = tot;
        i += 1;
    }
    for i in (0..n).rev() {
        let mut tot = b[i];
        for j in i + 1..n {
            tot -= a[i][j] * b[j];
        }
        b[i] = tot / a[i][i];
    }
}

fn invert_matrix(a: &mut [Vec<f64>], n: usize) {
    let mut ipvt = vec![0usize; n];
    lu_factor(a, n, &mut ipvt);
    let mut b = vec![0.0f64; n];
    let mut inva = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            b[j] = 0.0;
        }
        b[i] = 1.0;
        lu_solve(a, n, &ipvt, &mut b);
        for j in 0..n {
            inva[j][i] = b[j];
        }
    }
    for i in 0..n {
        for j in 0..n {
            a[i][j] = inva[i][j];
        }
    }
}

// Java StringTokenizer(desc, ",:+", true): delimiters are returned as tokens
fn tokenize_description(desc: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let mut cur = String::new();
    for c in desc.chars() {
        if c == ',' || c == ':' || c == '+' {
            if !cur.is_empty() {
                toks.push(cur.clone());
                cur.clear();
            }
            toks.push(c.to_string());
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        toks.push(cur);
    }
    toks
}

pub struct CustomTransformerElm {
    pub b: ElmBase,
    pub inductance: f64,
    pub coupling_coef: f64,
    pub description: String,
    pub coil_count: usize,
    pub node_count: usize,
    pub primary_coils: usize,
    coil_nodes: Vec<usize>,
    coil_inductances: Vec<f64>,
    coil_polarities: Vec<f64>,
    pub coil_currents: Vec<f64>,
    coil_cur_counts: Vec<f64>,
    coil_cur_source_values: Vec<f64>,
    node_currents: Vec<f64>,
    node_cur_counts: Vec<f64>,
    node_points: Vec<Pt>,
    node_taps: Vec<Pt>,
    pt_core: [Pt; 4],
    dots: Vec<Pt>,
    need_dots: bool,
    width: i32,
    xform_matrix: Vec<Vec<f64>>,
}

impl CustomTransformerElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut b = ElmBase::new(x, y, 0, 0);
        b.no_diagonal = true;
        let mut e = CustomTransformerElm {
            b,
            inductance: 4.0,
            coupling_coef: 0.999,
            description: "1,1:1".to_string(),
            coil_count: 0,
            node_count: 0,
            primary_coils: 0,
            coil_nodes: Vec::new(),
            coil_inductances: Vec::new(),
            coil_polarities: Vec::new(),
            coil_currents: Vec::new(),
            coil_cur_counts: Vec::new(),
            coil_cur_source_values: Vec::new(),
            node_currents: Vec::new(),
            node_cur_counts: Vec::new(),
            node_points: Vec::new(),
            node_taps: Vec::new(),
            pt_core: [Pt::new(0, 0); 4],
            dots: Vec::new(),
            need_dots: false,
            width: 32,
            xform_matrix: Vec::new(),
        };
        let desc = e.description.clone();
        e.parse_description(&desc);
        e
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut Toks) -> Self {
        let mut e = CustomTransformerElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 0);
        e.b.no_diagonal = true;
        e.width = 32;
        e.inductance = toks.next_f64().unwrap_or(4.0);
        e.coupling_coef = toks.next_f64().unwrap_or(0.999);
        e.description = unescape(toks.next_str().unwrap_or("1,1:1"));
        let coil_count = toks.next_i32().unwrap_or(0).max(0) as usize;
        e.coil_currents = vec![0.0; coil_count];
        for i in 0..coil_count {
            e.coil_currents[i] = toks.next_f64().unwrap_or(0.0);
        }
        let desc = e.description.clone();
        e.parse_description(&desc);
        e
    }

    fn is_trapezoidal(&self) -> bool {
        self.b.flags & FLAG_BACK_EULER == 0
    }

    pub fn parse_description(&mut self, desc: &str) -> bool {
        let toks = tokenize_description(desc);
        // count coils/nodes
        let mut coil_count = 0usize;
        let mut node_count = 0i32;
        for t in &toks {
            if t == "+" {
                node_count -= 1;
            }
            if t == "," || t == "+" || t == ":" {
                continue;
            }
            node_count += 2;
            coil_count += 1;
        }
        if coil_count == 0 || node_count <= 0 {
            return false;
        }
        let node_count = node_count as usize;
        self.coil_nodes = vec![0; coil_count];
        self.coil_inductances = vec![0.0; coil_count];
        // save coil currents if possible (needed for undumping)
        if self.coil_currents.len() != coil_count {
            self.coil_currents = vec![0.0; coil_count];
        }
        self.coil_cur_counts = vec![0.0; coil_count];
        self.coil_cur_source_values = vec![0.0; coil_count];
        self.coil_polarities = vec![0.0; coil_count];
        self.node_points = vec![Pt::new(0, 0); node_count];
        self.node_taps = vec![Pt::new(0, 0); node_count];
        self.node_currents = vec![0.0; node_count];
        self.node_cur_counts = vec![0.0; node_count];

        let mut idx = 0usize;
        let mut node_num = 0usize;
        let mut coil_num = 0usize;
        self.primary_coils = 0;
        let mut secondary = false;
        self.need_dots = false;
        loop {
            if idx >= toks.len() {
                return false;
            }
            let n: f64 = match toks[idx].parse() {
                Ok(v) => v,
                Err(_) => return false,
            };
            idx += 1;
            if n == 0.0 {
                return false;
            }
            self.coil_nodes[coil_num] = node_num;
            self.coil_inductances[coil_num] = n * n * self.inductance;
            self.coil_polarities[coil_num] = 1.0;
            if n < 0.0 {
                self.coil_polarities[coil_num] = -1.0;
                self.need_dots = true;
            }
            node_num += 2;
            coil_num += 1;
            if !secondary {
                self.primary_coils = coil_num;
            }
            if idx >= toks.len() {
                break;
            }
            let tok = &toks[idx];
            idx += 1;
            if tok == "," {
                continue;
            }
            if tok == "+" {
                node_num -= 1;
                continue;
            }
            if tok == ":" {
                if secondary {
                    return false;
                }
                secondary = true;
                continue;
            }
            return false;
        }
        self.coil_count = coil_count;
        self.node_count = node_count;
        self.b.alloc_nodes(node_count);
        self.set_points();
        true
    }
}

impl CircuitElm for CustomTransformerElm {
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
        ElmKind::CustomTransformer
    }
    fn dump_type(&self) -> u32 {
        406
    }
    fn dump_extra(&self) -> String {
        let mut s = format!(
            "{} {} {} {} ",
            fmt_f64(self.inductance),
            fmt_f64(self.coupling_coef),
            escape(&self.description),
            self.coil_count
        );
        for i in 0..self.coil_count {
            s.push_str(&fmt_f64(self.coil_currents[i]));
            s.push(' ');
        }
        s
    }

    fn post_count(&self) -> usize {
        self.node_count
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        let xx = grid.snap(xx);
        let mut yy = grid.snap(yy);
        if xx == self.b.x {
            yy = self.b.y;
        }
        self.b.x2 = xx;
        self.b.y2 = yy;
        self.set_points();
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.point2.y = self.b.point1.y;
        self.b.dn = (self.b.point1.x - self.b.point2.x).abs() as f64;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        if dn == 0.0 {
            return;
        }
        let ce = 0.5 - 12.0 / dn;
        let cd = 0.5 - 2.0 / dn;
        let primary_nodes = if self.primary_coils == self.coil_count {
            self.node_count
        } else {
            self.coil_nodes[self.primary_coils]
        };
        let mut max_width = 0.0f64;
        for step in 0..2 {
            let mut c = 0usize;
            let mut offset = 0.0f64;
            for i in 0..self.node_count {
                if i == primary_nodes {
                    offset = 0.0;
                }
                if step == 1 {
                    if i == primary_nodes.wrapping_sub(1) || i == self.node_count - 1 {
                        offset = max_width;
                    }
                    let (f, ft) = if i < primary_nodes {
                        (0.0, ce)
                    } else {
                        (1.0, 1.0 - ce)
                    };
                    self.node_points[i] = interp_point_off(p1, p2, f, -offset);
                    self.node_taps[i] = interp_point_off(p1, p2, ft, -offset);
                }
                max_width = max_width.max(offset);
                let nn = if c < self.coil_count {
                    self.coil_nodes[c]
                } else {
                    usize::MAX
                };
                if nn == i {
                    // first node of a coil, make room
                    c += 1;
                    offset += self.width as f64;
                } else {
                    // last node of a coil, make small gap
                    offset += 16.0;
                }
            }
        }
        for i in (0..4).step_by(2) {
            let h = if i == 2 { -max_width } else { 0.0 };
            self.pt_core[i] = interp_point_off(p1, p2, cd, h);
            self.pt_core[i + 1] = interp_point_off(p1, p2, 1.0 - cd, h);
        }
        if self.need_dots {
            self.dots = vec![Pt::new(0, 0); self.coil_count];
            let dotp = (7.0 / self.width as f64).abs();
            for i in 0..self.coil_count {
                let n = self.coil_nodes[i];
                let f = if self.coil_polarities[i] > 0.0 {
                    dotp
                } else {
                    1.0 - dotp
                };
                let g = if i < self.primary_coils { -7.0 } else { 7.0 };
                self.dots[i] = interp_point_off(self.node_taps[n], self.node_taps[n + 1], f, g);
            }
        } else {
            self.dots = Vec::new();
        }
    }

    fn get_post(&self, n: usize) -> Pt {
        self.node_points[n]
    }

    fn reset(&mut self) {
        for i in 0..self.coil_count {
            self.coil_currents[i] = 0.0;
            self.coil_cur_source_values[i] = 0.0;
            self.coil_cur_counts[i] = 0.0;
        }
        for i in 0..self.node_count {
            self.b.volts[i] = 0.0;
            self.node_currents[i] = 0.0;
            self.node_cur_counts[i] = 0.0;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let n = self.coil_count;
        if n == 0 {
            return;
        }
        let mut m = vec![vec![0.0f64; n]; n];
        for i in 0..n {
            m[i][i] = self.coil_inductances[i];
        }
        for i in 0..n {
            for j in 0..i {
                let v = self.coupling_coef
                    * (self.coil_inductances[i] * self.coil_inductances[j]).sqrt()
                    * self.coil_polarities[i]
                    * self.coil_polarities[j];
                m[i][j] = v;
                m[j][i] = v;
            }
        }
        invert_matrix(&mut m, n);
        let ts = if self.is_trapezoidal() {
            cx.time_step / 2.0
        } else {
            cx.time_step
        };
        for i in 0..n {
            for j in 0..n {
                m[i][j] *= ts;
                let ni = self.coil_nodes[i];
                let nj = self.coil_nodes[j];
                let (a0, a1) = (self.b.nodes[ni], self.b.nodes[ni + 1]);
                let (b0, b1) = (self.b.nodes[nj], self.b.nodes[nj + 1]);
                if i == j {
                    cx.stamp_conductance(a0, a1, m[i][i]);
                } else {
                    cx.stamp_vc_current_source(a0, a1, b0, b1, m[i][j]);
                }
            }
        }
        self.xform_matrix = m;
        for i in 0..self.node_count {
            cx.stamp_right_side_changes(self.b.nodes[i]);
        }
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        for i in 0..self.coil_count {
            let mut val = self.coil_currents[i];
            if self.is_trapezoidal() {
                for j in 0..self.coil_count {
                    let n = self.coil_nodes[j];
                    let voltdiff = self.b.volts[n] - self.b.volts[n + 1];
                    val += voltdiff * self.xform_matrix[i][j];
                }
            }
            self.coil_cur_source_values[i] = val;
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        for i in 0..self.coil_count {
            let n = self.coil_nodes[i];
            cx.stamp_current_source(self.b.nodes[n], self.b.nodes[n + 1], self.coil_cur_source_values[i]);
        }
    }

    fn calculate_current(&mut self) {
        for i in 0..self.node_count {
            self.node_currents[i] = 0.0;
        }
        for i in 0..self.coil_count {
            let mut val = self.coil_cur_source_values[i];
            if !self.xform_matrix.is_empty() {
                for j in 0..self.coil_count {
                    let n = self.coil_nodes[j];
                    let voltdiff = self.b.volts[n] - self.b.volts[n + 1];
                    val += voltdiff * self.xform_matrix[i][j];
                }
            }
            self.coil_currents[i] = val;
            let ni = self.coil_nodes[i];
            self.node_currents[ni] += val;
            self.node_currents[ni + 1] -= val;
        }
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        -self.node_currents[n]
    }

    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        for i in 0..self.coil_count {
            if compare_pair(n1, n2, self.coil_nodes[i], self.coil_nodes[i] + 1) {
                return true;
            }
        }
        false
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        for i in 0..self.node_count {
            self.set_voltage_color(g, self.b.volts[i]);
            draw_thick_line(g, self.node_points[i], self.node_taps[i]);
        }
        for i in 0..self.coil_count {
            let n = self.coil_nodes[i];
            self.set_voltage_color(g, self.b.volts[n]);
            let w = self.coil_currents[i] * (self.b.volts[n] - self.b.volts[n + 1]);
            self.set_power_color_w(g, w);
            let hs = if i >= self.primary_coils { -6.0 } else { 6.0 };
            draw_coil(g, hs, self.node_taps[n], self.node_taps[n + 1]);
            if !self.dots.is_empty() {
                g.g.set_color(if self.needs_highlight() {
                    Color::CYAN
                } else {
                    g.light_gray_color()
                });
                g.g.fill_oval(self.dots[i].x - 2, self.dots[i].y - 2, 5, 5);
            }
        }
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        for i in 0..2 {
            draw_thick_line(g, self.pt_core[i], self.pt_core[i + 2]);
        }
        for i in 0..self.coil_count {
            let cc = self.update_dot_count_cur(g, self.coil_currents[i], self.coil_cur_counts[i]);
            self.coil_cur_counts[i] = cc;
            let ni = self.coil_nodes[i];
            self.draw_dots(g, self.node_taps[ni], self.node_taps[ni + 1], cc);
        }
        for i in 0..self.node_count {
            let cc = self.update_dot_count_cur(g, self.node_currents[i], self.node_cur_counts[i]);
            self.node_cur_counts[i] = cc;
            self.draw_dots(g, self.node_points[i], self.node_taps[i], cc);
        }
        self.draw_posts(g);
        if self.node_count > 0 {
            let (a, b) = (self.node_points[0], self.node_points[self.node_count - 1]);
            self.b.set_bbox(a.x, a.y, b.x, b.y);
        }
        let (c0, c3) = (self.pt_core[0], self.pt_core[3]);
        self.b.adjust_bbox(c0.x, c0.y, c3.x, c3.y);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("transformer (custom)".to_string());
        arr.push(format!("L = {}", get_unit_text(self.inductance, "H")));
        for i in 0..self.coil_count {
            let ni = self.coil_nodes[i];
            arr.push(format!(
                "Vd{} = {}",
                i + 1,
                get_voltage_text(self.b.volts[ni] - self.b.volts[ni + 1])
            ));
            arr.push(format!("I{} = {}", i + 1, get_current_text(self.coil_currents[i])));
        }
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Base Inductance (H)", self.inductance)),
            1 => Some(EditInfo::text("Description", self.description.clone())),
            2 => Some(EditInfo::value("Coupling Coefficient", self.coupling_coef)),
            3 => Some(EditInfo::checkbox(
                "Trapezoidal Approximation",
                self.is_trapezoidal(),
            )),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.inductance = *x;
                    let desc = self.description.clone();
                    self.parse_description(&desc);
                }
            }
            (1, EditValue::Text(s)) => {
                if *s != self.description {
                    if !self.parse_description(s) {
                        let desc = self.description.clone();
                        self.parse_description(&desc);
                    } else {
                        self.description = s.clone();
                    }
                    self.set_points();
                }
            }
            (2, EditValue::Num(x)) => {
                if *x > 0.0 && *x < 1.0 {
                    self.coupling_coef = *x;
                    let desc = self.description.clone();
                    self.parse_description(&desc);
                }
            }
            (3, EditValue::Bool(on)) => {
                if *on {
                    self.b.flags &= !FLAG_BACK_EULER;
                } else {
                    self.b.flags |= FLAG_BACK_EULER;
                }
                let desc = self.description.clone();
                self.parse_description(&desc);
            }
            _ => {}
        }
        false
    }
}
