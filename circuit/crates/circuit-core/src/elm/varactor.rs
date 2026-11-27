//! VaractorElm, port of VaractorElm.java (voltage-dependent capacitor,
//! built on top of DiodeElm).

use super::diode::DiodeElm;
use super::models::ModelRegistry;
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, Pt};

pub struct VaractorElm {
    pub d: DiodeElm,
    pub base_capacitance: f64,
    pub capacitance: f64,
    cap_current: f64,
    // volt diff from last timestep (DiodeElm.diode.lastvoltdiff is the one
    // from the last iteration)
    capvolt_diff: f64,
    comp_resistance: f64,
    volt_source_value: f64,
    poly: Vec<Pt>,
    cathode: (Pt, Pt),
    plate1: (Pt, Pt),
    plate2: (Pt, Pt),
}

impl VaractorElm {
    pub fn new(x: i32, y: i32, models: &mut ModelRegistry) -> Self {
        let mut d = DiodeElm::new(x, y, models);
        // posts 0,1 plus one internal node for the capacitor companion
        d.b.alloc_nodes(3);
        VaractorElm {
            d,
            base_capacitance: 4e-12,
            capacitance: 4e-12,
            cap_current: 0.0,
            capvolt_diff: 0.0,
            comp_resistance: 0.0,
            volt_source_value: 0.0,
            poly: Vec::new(),
            cathode: (Pt::new(0, 0), Pt::new(0, 0)),
            plate1: (Pt::new(0, 0), Pt::new(0, 0)),
            plate2: (Pt::new(0, 0), Pt::new(0, 0)),
        }
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
        models: &mut ModelRegistry,
    ) -> Self {
        let d = DiodeElm::from_dump(x, y, x2, y2, f, toks, models);
        let mut e = VaractorElm {
            capvolt_diff: toks.next_f64().unwrap_or(0.0),
            base_capacitance: toks.next_f64().unwrap_or(4e-12),
            capacitance: 4e-12,
            cap_current: 0.0,
            comp_resistance: 0.0,
            volt_source_value: 0.0,
            poly: Vec::new(),
            cathode: (Pt::new(0, 0), Pt::new(0, 0)),
            plate1: (Pt::new(0, 0), Pt::new(0, 0)),
            plate2: (Pt::new(0, 0), Pt::new(0, 0)),
            d,
        };
        e.d.b.alloc_nodes(3);
        e.set_points();
        e
    }
}

impl CircuitElm for VaractorElm {
    fn base(&self) -> &ElmBase {
        &self.d.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.d.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Varactor
    }
    fn dump_type(&self) -> u32 {
        176
    }
    fn default_flags(&self) -> u32 {
        self.d.default_flags()
    }
    fn dump_flags(&self) -> u32 {
        self.d.dump_flags()
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {}",
            self.d.dump_extra(),
            fmt_f64(self.capvolt_diff),
            fmt_f64(self.base_capacitance)
        )
    }
    fn dump_model(&mut self, models: &mut ModelRegistry) -> Option<String> {
        self.d.dump_model(models)
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn internal_node_count(&self) -> usize {
        1
    }
    fn voltage_source_count(&self) -> usize {
        1
    }

    fn reset(&mut self) {
        self.d.reset();
        self.capvolt_diff = 0.0;
    }

    fn set_current(&mut self, _vn: usize, c: f64) {
        self.cap_current = c;
    }

    fn calculate_current(&mut self) {
        self.d.calculate_current();
        self.d.b.current += self.cap_current;
    }

    fn set_node_voltage(&mut self, n: usize, v: f64) {
        self.d.b.volts[n] = v;
        self.calculate_current();
        self.capvolt_diff = self.d.b.volts[0] - self.d.b.volts[1];
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        self.d.step_finished(cx);
    }

    fn set_points(&mut self) {
        self.d.set_points();
        let hs = 8.0;
        let platef = 0.6;
        let (l1, l2) = (self.d.b.lead1, self.d.b.lead2);
        let (pa0, pa1) = interp_point2(l1, l2, 0.0, hs);
        self.cathode = interp_point2(l1, l2, platef, hs);
        let arrow_point = interp_point(l1, l2, platef);
        self.poly = vec![pa0, pa1, arrow_point];
        self.plate1 = interp_point2(l1, l2, platef, hs);
        self.plate2 = interp_point2(l1, l2, 1.0, hs);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.d.stamp(cx);
        let nodes = self.d.b.nodes.clone();
        let vs = self.d.b.volt_source;
        cx.stamp_voltage_source_var(nodes[0], nodes[2], vs);
        cx.stamp_non_linear(nodes[2]);
    }

    fn start_iteration(&mut self, cx: &mut Cx) {
        // capacitor companion model using trapezoidal approximation
        // (Thevenin equivalent) consists of a voltage source in
        // series with a resistor
        let c0 = self.base_capacitance;
        self.capacitance = if self.capvolt_diff > 0.0 {
            c0
        } else {
            c0 / (1.0 - self.capvolt_diff / self.d.model.fwdrop).powf(0.5)
        };
        self.comp_resistance = cx.time_step / (2.0 * self.capacitance);
        self.volt_source_value = -self.capvolt_diff - self.cap_current * self.comp_resistance;
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.d.do_step(cx);
        let nodes = self.d.b.nodes.clone();
        let vs = self.d.b.volt_source;
        cx.stamp_resistor(nodes[2], nodes[1], self.comp_resistance);
        cx.update_voltage_source(nodes[0], nodes[2], vs, self.volt_source_value);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.d.b.point1, self.d.b.point2);
        self.d.b.set_bbox_w(p1, p2, 8.0);
        let (v1, v2) = (self.d.b.volts[0], self.d.b.volts[1]);
        // draw leads and diode arrow
        self.d.draw_2_leads(g);
        self.set_voltage_color(g, v1);
        self.set_power_color(g);
        let poly = self.poly.clone();
        g.g.fill_polygon(&poly);
        self.set_voltage_color(g, v2);
        self.set_power_color(g);
        draw_thick_line(g, self.cathode.0, self.cathode.1);
        // draw first plate
        self.set_voltage_color(g, v1);
        draw_thick_line(g, self.plate1.0, self.plate1.1);
        if g.show_power {
            g.g.set_color(Color::GRAY);
        }
        // draw second plate
        self.set_voltage_color(g, v2);
        draw_thick_line(g, self.plate2.0, self.plate2.1);
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.d.get_info(arr);
        arr[0] = "varactor".to_string();
        arr.push(format!(
            "C = {}",
            super::get_unit_text(self.capacitance, "F")
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 1 {
            Some(EditInfo::value(
                "Capacitance @ 0V (F)",
                self.base_capacitance,
            ))
        } else {
            self.d.get_edit_info(n)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 1 {
            if let EditValue::Num(x) = v {
                self.base_capacitance = *x;
            }
            return false;
        }
        self.d.set_edit_value(n, v)
    }
}
