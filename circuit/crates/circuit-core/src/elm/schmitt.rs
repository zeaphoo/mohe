//! InvertingSchmittElm (183) + SchmittElm (182), ports of
//! InvertingSchmittElm.java / SchmittElm.java. SchmittElm extends
//! InvertingSchmittElm in Java; here it wraps it.

use std::any::Any;
use std::cell::Cell;

use super::{draw_thick_circle, draw_thick_polygon, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::fmt_f64;
use crate::geom::{distance, interp_point, interp_point2, interp_point_off, Pt};

pub struct InvertingSchmittElm {
    pub b: ElmBase,
    pub slew_rate: f64, // V/ns
    pub lower_trigger: f64,
    pub upper_trigger: f64,
    pub state: bool,
    pub logic_on_level: f64,
    pub logic_off_level: f64,
    // Java instance fields dlt/dut assigned in getEditInfo
    dlt: Cell<f64>,
    dut: Cell<f64>,
    pub gate_poly: Vec<Pt>,
    pub symbol_poly: Vec<Pt>,
    pub pcircle: Pt,
}

// port of CircuitElm.getSchmittPolygon
fn schmitt_polygon(lead1: Pt, lead2: Pt, gsize: f64, ctr: f64) -> Vec<Pt> {
    let hs = 3.0 * gsize;
    let h1 = 3.0 * gsize;
    let h2 = h1 * 2.0;
    let len = distance(lead1, lead2);
    if len == 0.0 {
        return vec![lead1; 6];
    }
    vec![
        interp_point_off(lead1, lead2, ctr - h2 / len, hs),
        interp_point_off(lead1, lead2, ctr + h1 / len, hs),
        interp_point_off(lead1, lead2, ctr + h1 / len, -hs),
        interp_point_off(lead1, lead2, ctr + h2 / len, -hs),
        interp_point_off(lead1, lead2, ctr - h1 / len, -hs),
        interp_point_off(lead1, lead2, ctr - h1 / len, hs),
    ]
}

impl InvertingSchmittElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut b = ElmBase::new(x, y, 0, 2);
        b.no_diagonal = true;
        InvertingSchmittElm {
            b,
            slew_rate: 0.5,
            lower_trigger: 1.66,
            upper_trigger: 3.33,
            state: false,
            logic_on_level: 5.0,
            logic_off_level: 0.0,
            dlt: Cell::new(0.0),
            dut: Cell::new(0.0),
            gate_poly: Vec::new(),
            symbol_poly: Vec::new(),
            pcircle: Pt::new(0, 0),
        }
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let mut e = InvertingSchmittElm::new(x, y);
        e.b = {
            let mut b = ElmBase::from_dump(x, y, x2, y2, f, 2);
            b.no_diagonal = true;
            b
        };
        // Java try block: stop at the first missing/bad token
        if let Some(v) = toks.next_f64() {
            e.slew_rate = v;
            if let Some(v) = toks.next_f64() {
                e.lower_trigger = v;
                if let Some(v) = toks.next_f64() {
                    e.upper_trigger = v;
                    if let Some(v) = toks.next_f64() {
                        e.logic_on_level = v;
                        if let Some(v) = toks.next_f64() {
                            e.logic_off_level = v;
                        }
                    }
                }
            }
        }
        e
    }

    pub fn dump_extra_schmitt(&self) -> String {
        format!(
            "{} {} {} {} {}",
            fmt_f64(self.slew_rate),
            fmt_f64(self.lower_trigger),
            fmt_f64(self.upper_trigger),
            fmt_f64(self.logic_on_level),
            fmt_f64(self.logic_off_level)
        )
    }

    // Java InvertingSchmittElm.setPoints geometry (shared with SchmittElm)
    pub fn setup_points_inv(&mut self) {
        self.b.set_points_inner();
        let dn = self.b.dn;
        if dn == 0.0 {
            return;
        }
        let hs = 16.0;
        let mut ww = 16.0;
        if ww > dn / 2.0 {
            ww = (dn / 2.0) as i32 as f64;
        }
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.lead1 = interp_point(p1, p2, 0.5 - ww / dn);
        self.b.lead2 = interp_point(p1, p2, 0.5 + (ww + 2.0) / dn);
        self.pcircle = interp_point(p1, p2, 0.5 + (ww - 2.0) / dn);
        let (t0, t1) = interp_point2(self.b.lead1, self.b.lead2, 0.0, hs);
        let t2 = interp_point(p1, p2, 0.5 + (ww - 5.0) / dn);
        self.gate_poly = vec![t0, t1, t2];
        self.symbol_poly = schmitt_polygon(self.b.lead1, self.b.lead2, 1.0, 0.3);
        self.b.set_bbox_w(p1, p2, hs);
    }

    // Java InvertingSchmittElm.doStep
    pub fn do_step_inv(&mut self, cx: &mut Cx) {
        let v0 = self.b.volts[1];
        let out;
        if self.state {
            // Output is high
            if self.b.volts[0] > self.upper_trigger {
                self.state = false;
                out = self.logic_off_level;
            } else {
                out = self.logic_on_level;
            }
        } else {
            // Output is low
            if self.b.volts[0] < self.lower_trigger {
                self.state = true;
                out = self.logic_on_level;
            } else {
                out = self.logic_off_level;
            }
        }
        let max_step = self.slew_rate * cx.time_step * 1e9;
        let out = (v0 + max_step).min(out).max(v0 - max_step);
        cx.update_voltage_source(0, self.b.nodes[1], self.b.volt_source, out);
    }

    pub fn draw_schmitt(&mut self, g: &mut DrawCtx, bubble: bool) {
        self.draw_posts(g);
        self.draw_2_leads(g);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        let gp = self.gate_poly.clone();
        draw_thick_polygon(g, &gp);
        g.g.set_line_width(2.0);
        let sp = self.symbol_poly.clone();
        g.g.polyline(&sp);
        g.g.set_line_width(1.0);
        if bubble {
            draw_thick_circle(g, self.pcircle.x, self.pcircle.y, 3.0);
        }
        let (cur, cc) = (self.b.current, self.b.cur_count);
        self.b.cur_count = self.update_dot_count_cur(g, cur, cc);
        let (l2, p2, cc) = (self.b.lead2, self.b.point2, self.b.cur_count);
        self.draw_dots(g, l2, p2, cc);
    }

    pub fn get_schmitt_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => {
                self.dlt.set(self.lower_trigger);
                Some(EditInfo::value("Lower threshold (V)", self.lower_trigger))
            }
            1 => {
                self.dut.set(self.upper_trigger);
                Some(EditInfo::value("Upper threshold (V)", self.upper_trigger))
            }
            2 => Some(EditInfo::value("Slew Rate (V/ns)", self.slew_rate)),
            3 => Some(EditInfo::value("High Voltage (V)", self.logic_on_level)),
            4 => Some(EditInfo::value("Low Voltage (V)", self.logic_off_level)),
            _ => None,
        }
    }

    pub fn set_schmitt_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            match n {
                0 => self.dlt.set(*x),
                1 => self.dut.set(*x),
                2 => self.slew_rate = *x,
                3 => self.logic_on_level = *x,
                4 => self.logic_off_level = *x,
                _ => {}
            }
            let (dlt, dut) = (self.dlt.get(), self.dut.get());
            if dlt > dut {
                self.upper_trigger = dlt;
                self.lower_trigger = dut;
            } else {
                self.upper_trigger = dut;
                self.lower_trigger = dlt;
            }
        }
        false
    }
}

impl CircuitElm for InvertingSchmittElm {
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
        ElmKind::InvertingSchmitt
    }
    fn dump_type(&self) -> u32 {
        183
    }
    fn dump_extra(&self) -> String {
        self.dump_extra_schmitt()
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
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 1 {
            self.b.current
        } else {
            0.0
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_voltage_source_var(0, self.b.nodes[1], self.b.volt_source);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.do_step_inv(cx);
    }

    fn set_points(&mut self) {
        self.setup_points_inv();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.draw_schmitt(g, true);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("inverting Schmitt trigger".to_string());
        arr.push(format!(
            "Vi = {}",
            crate::unitfmt::get_voltage_text(self.b.volts[0])
        ));
        arr.push(format!(
            "Vo = {}",
            crate::unitfmt::get_voltage_text(self.b.volts[1])
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.get_schmitt_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.set_schmitt_edit_value(n, v)
    }
}

// SchmittElm extends InvertingSchmittElm in Java (non-inverting behavior,
// no bubble, dump type 182)
pub struct SchmittElm {
    pub inv: InvertingSchmittElm,
}

impl SchmittElm {
    pub fn new(x: i32, y: i32) -> Self {
        SchmittElm {
            inv: InvertingSchmittElm::new(x, y),
        }
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        SchmittElm {
            inv: InvertingSchmittElm::from_dump(x, y, x2, y2, f, toks),
        }
    }
}

impl CircuitElm for SchmittElm {
    fn base(&self) -> &ElmBase {
        &self.inv.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.inv.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Schmitt
    }
    fn dump_type(&self) -> u32 {
        182
    }
    fn dump_extra(&self) -> String {
        self.inv.dump_extra_schmitt()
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
    fn get_voltage_diff(&self) -> f64 {
        self.inv.b.volts[0]
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 1 {
            self.inv.b.current
        } else {
            0.0
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_voltage_source_var(0, self.inv.b.nodes[1], self.inv.b.volt_source);
    }

    // Java SchmittElm.doStep (non-inverting)
    fn do_step(&mut self, cx: &mut Cx) {
        let v0 = self.inv.b.volts[1];
        let out;
        if self.inv.state {
            // Output is high
            if self.inv.b.volts[0] > self.inv.upper_trigger {
                self.inv.state = false;
                out = self.inv.logic_on_level;
            } else {
                out = self.inv.logic_off_level;
            }
        } else {
            // Output is low
            if self.inv.b.volts[0] < self.inv.lower_trigger {
                self.inv.state = true;
                out = self.inv.logic_off_level;
            } else {
                out = self.inv.logic_on_level;
            }
        }
        let max_step = self.inv.slew_rate * cx.time_step * 1e9;
        let out = (v0 + max_step).min(out).max(v0 - max_step);
        cx.update_voltage_source(
            0,
            self.inv.b.nodes[1],
            self.inv.b.volt_source,
            out,
        );
    }

    // Java SchmittElm.setPoints: super.setPoints() then recompute lead2/gate
    fn set_points(&mut self) {
        self.inv.setup_points_inv();
        let dn = self.inv.b.dn;
        if dn == 0.0 {
            return;
        }
        let hs = 16.0;
        let mut ww = 16.0;
        if ww > dn / 2.0 {
            ww = (dn / 2.0) as i32 as f64;
        }
        let (p1, p2) = (self.inv.b.point1, self.inv.b.point2);
        self.inv.b.lead1 = interp_point(p1, p2, 0.5 - ww / dn);
        self.inv.b.lead2 = interp_point(p1, p2, 0.5 + (ww - 3.0) / dn);
        let (t0, t1) = interp_point2(self.inv.b.lead1, self.inv.b.lead2, 0.0, hs);
        let t2 = interp_point(p1, p2, 0.5 + (ww - 5.0) / dn);
        self.inv.gate_poly = vec![t0, t1, t2];
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.inv.draw_schmitt(g, false);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("Schmitt Trigger".to_string());
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.inv.get_schmitt_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.inv.set_schmitt_edit_value(n, v)
    }
}
