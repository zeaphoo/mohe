//! CapacitorElm / PolarCapacitorElm, port of CapacitorElm.java, PolarCapacitorElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm, FLAG_BACK_EULER};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, interp_point_off, Pt};

pub struct CapacitorElm {
    pub b: ElmBase,
    pub capacitance: f64,
    pub comp_resistance: f64,
    pub volt_diff: f64,
    pub initial_voltage: f64,
    pub cur_source_value: f64,
    plate1: (Pt, Pt),
    plate2: (Pt, Pt),
    // non-null for PolarCapacitorElm
    plate_points: Option<Vec<Pt>>,
    plus_point: Pt,
}

impl CapacitorElm {
    pub fn new(x: i32, y: i32) -> Self {
        CapacitorElm {
            b: ElmBase::new(x, y, 0, 2),
            capacitance: 1e-5,
            comp_resistance: 0.0,
            volt_diff: 0.0,
            initial_voltage: 1e-3,
            cur_source_value: 0.0,
            plate1: (Pt::new(0, 0), Pt::new(0, 0)),
            plate2: (Pt::new(0, 0), Pt::new(0, 0)),
            plate_points: None,
            plus_point: Pt::new(0, 0),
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
        let mut e = CapacitorElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.capacitance = toks.next_f64().unwrap_or(1e-5);
        e.volt_diff = toks.next_f64().unwrap_or(0.0);
        e.initial_voltage = toks.next_f64().unwrap_or(1e-3);
        e.set_points();
        e
    }

    pub fn is_trapezoidal(&self) -> bool {
        self.b.flags & FLAG_BACK_EULER == 0
    }

    fn draw_impl(&mut self, g: &mut DrawCtx) {
        let hs = 12.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        // draw first lead and plate
        self.set_voltage_color(g, self.b.volts[0]);
        draw_thick_line(g, p1, self.b.lead1);
        self.set_power_color(g);
        draw_thick_line(g, self.plate1.0, self.plate1.1);
        if g.show_power {
            g.g.set_color(crate::color::Color::GRAY);
        }
        // draw second lead and plate
        self.set_voltage_color(g, self.b.volts[1]);
        draw_thick_line(g, p2, self.b.lead2);
        self.set_power_color(g);
        match &self.plate_points {
            None => draw_thick_line(g, self.plate2.0, self.plate2.1),
            Some(pts) => {
                for i in 0..7 {
                    draw_thick_line(g, pts[i], pts[i + 1]);
                }
            }
        }
        self.update_dot_count(g);
        let cc = self.b.cur_count;
        let l1 = self.b.lead1;
        let l2 = self.b.lead2;
        if !g.drag_elm_active {
            self.draw_dots(g, p1, l1, cc);
            self.draw_dots(g, p2, l2, -cc);
        }
        self.draw_posts(g);
        if g.show_values {
            let s = super::get_short_unit_text(self.capacitance, "F");
            self.draw_values(g, &s, hs);
        }
    }
}

impl CircuitElm for CapacitorElm {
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
        ElmKind::Capacitor
    }
    fn dump_type(&self) -> u32 {
        b'c' as u32
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {}",
            fmt_f64(self.capacitance),
            fmt_f64(self.volt_diff),
            fmt_f64(self.initial_voltage)
        )
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let f = (self.b.dn / 2.0 - 4.0) / self.b.dn;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.lead1 = interp_point(p1, p2, f);
        self.b.lead2 = interp_point(p1, p2, 1.0 - f);
        self.plate1 = interp_point2(p1, p2, f, 12.0);
        self.plate2 = interp_point2(p1, p2, 1.0 - f, 12.0);
    }

    fn set_node_voltage(&mut self, n: usize, v: f64) {
        self.b.volts[n] = v;
        self.calculate_current();
        self.volt_diff = self.b.volts[0] - self.b.volts[1];
    }

    fn reset(&mut self) {
        let n = self.post_count() + self.internal_node_count();
        for i in 0..self.b.volts.len().min(n) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
        self.b.current = 0.0;
        self.cur_source_value = 0.0;
        // put small charge on caps when reset to start oscillators
        self.volt_diff = self.initial_voltage;
    }

    fn shorted(&mut self) {
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
        self.volt_diff = 0.0;
        self.b.current = 0.0;
        self.cur_source_value = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        // capacitor companion model using trapezoidal approximation
        // (Norton equivalent): current source in parallel with a resistor
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        if self.is_trapezoidal() {
            self.comp_resistance = cx.time_step / (2.0 * self.capacitance);
        } else {
            self.comp_resistance = cx.time_step / self.capacitance;
        }
        cx.stamp_resistor(n0, n1, self.comp_resistance);
        cx.stamp_right_side_changes(n0);
        cx.stamp_right_side_changes(n1);
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        if self.is_trapezoidal() {
            self.cur_source_value = -self.volt_diff / self.comp_resistance - self.b.current;
        } else {
            self.cur_source_value = -self.volt_diff / self.comp_resistance;
        }
    }

    fn calculate_current(&mut self) {
        let voltdiff = self.b.volts[0] - self.b.volts[1];
        // compResistance might be 0 if called before stamp()
        if self.comp_resistance > 0.0 {
            self.b.current = voltdiff / self.comp_resistance + self.cur_source_value;
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_current_source(n0, n1, self.cur_source_value);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.draw_impl(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("capacitor".to_string());
        self.get_basic_info(arr);
        arr.push(format!(
            "C = {}",
            super::get_unit_text(self.capacitance, "F")
        ));
        arr.push(format!("P = {}", super::get_unit_text(self.get_power(), "W")));
    }

    fn get_scope_text(&self) -> String {
        format!(
            "capacitor, {}",
            super::get_unit_text(self.capacitance, "F")
        )
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Capacitance (F)", self.capacitance)),
            1 => Some(EditInfo::checkbox(
                "Trapezoidal Approximation",
                self.is_trapezoidal(),
            )),
            2 => Some(EditInfo::value(
                "Initial Voltage (on Reset)",
                self.initial_voltage,
            )),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.capacitance = *x;
                }
            }
            (1, EditValue::Bool(b)) => {
                if *b {
                    self.b.flags &= !FLAG_BACK_EULER;
                } else {
                    self.b.flags |= FLAG_BACK_EULER;
                }
            }
            (2, EditValue::Num(x)) => self.initial_voltage = *x,
            _ => {}
        }
        false
    }
}

pub struct PolarCapacitorElm {
    pub c: CapacitorElm,
    pub max_negative_voltage: f64,
}

impl PolarCapacitorElm {
    pub fn new(x: i32, y: i32) -> Self {
        PolarCapacitorElm {
            c: CapacitorElm::new(x, y),
            max_negative_voltage: 1.0,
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
        let c = CapacitorElm::from_dump(x, y, x2, y2, f, toks);
        let mut e = PolarCapacitorElm {
            c,
            max_negative_voltage: 1.0,
        };
        e.max_negative_voltage = toks.next_f64().unwrap_or(1.0);
        e.set_points();
        e
    }
}

impl CircuitElm for PolarCapacitorElm {
    fn base(&self) -> &ElmBase {
        &self.c.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.c.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::PolarCapacitor
    }
    fn dump_type(&self) -> u32 {
        209
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {}",
            self.c.dump_extra(),
            crate::dump::fmt_f64(self.max_negative_voltage)
        )
    }

    fn set_points(&mut self) {
        self.c.set_points();
        let f = (self.c.b.dn / 2.0 - 4.0) / self.c.b.dn;
        let mut pts = Vec::with_capacity(8);
        for i in 0..8 {
            let q = (i as f64 - 3.5) / 3.5;
            pts.push(interp_point_off(
                self.c.plate2.0,
                self.c.plate2.1,
                i as f64 / 7.0,
                5.0 * (1.0 - (1.0 - q * q).sqrt()),
            ));
        }
        let (p1, p2) = (self.c.b.point1, self.c.b.point2);
        let mut plus = interp_point_off(p1, p2, f - 8.0 / self.c.b.dn, -10.0 * self.c.b.dsign as f64);
        if self.c.b.y2 > self.c.b.y {
            plus.y += 4;
        }
        if self.c.b.y > self.c.b.y2 {
            plus.y += 3;
        }
        self.c.plate_points = Some(pts);
        self.c.plus_point = plus;
    }

    fn set_node_voltage(&mut self, n: usize, v: f64) {
        self.c.set_node_voltage(n, v);
    }
    fn reset(&mut self) {
        self.c.reset();
    }
    fn shorted(&mut self) {
        self.c.shorted();
    }
    fn stamp(&mut self, cx: &mut Cx) {
        self.c.stamp(cx);
    }
    fn start_iteration(&mut self, cx: &mut Cx) {
        self.c.start_iteration(cx);
    }
    fn calculate_current(&mut self) {
        self.c.calculate_current();
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.c.do_step(cx);
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        let vd = self.get_voltage_diff();
        if vd < 0.0 && vd < -self.max_negative_voltage {
            cx.stop("capacitor exceeded max reverse voltage");
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.c.draw_impl(g);
        g.g.set_color(g.white_color());
        let sz = g.font_size;
        let w = g.g.text_width("+", sz);
        let pp = self.c.plus_point;
        g.g.text("+", pp.x as f64 - w / 2.0, pp.y as f64, sz);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.c.get_info(arr);
        arr[0] = "capacitor (polarized)".to_string();
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::value("Max Reverse Voltage", self.max_negative_voltage))
        } else {
            self.c.get_edit_info(n)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 2 {
            if let EditValue::Num(x) = v {
                if *x >= 0.0 {
                    self.max_negative_voltage = *x;
                }
            }
        }
        self.c.set_edit_value(n, v)
    }
}
