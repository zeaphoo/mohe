//! JfetElm + NJfetElm/PJfetElm, port of JfetElm.java / NJfetElm.java /
//! PJfetElm.java. A JFET is simulated as a MOSFET (with the body diode
//! disabled) plus a gate-channel diode.

use super::diode::Diode;
use super::mosfet::{MosfetElm, FLAG_BODY_DIODE, FLAG_PNP};
use super::{calc_arrow, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub struct JfetElm {
    pub b: ElmBase,
    pub m: MosfetElm,
    pub diode: Diode,
    pub gate_current: f64,
    curcountg: f64,
    curcounts: f64,
    curcountd: f64,
    src: [Pt; 3],
    drn: [Pt; 3],
    gate_pt: Pt,
    gate_poly: Vec<Pt>,
    arrow_poly: Vec<Pt>,
}

impl JfetElm {
    pub fn new(x: i32, y: i32, pnp_flag: bool) -> Self {
        let mut m = MosfetElm::new(x, y, pnp_flag);
        // Java JfetElm.showBulk() == false disables the body diode
        m.b.flags &= !FLAG_BODY_DIODE;
        // these values are taken from Hayes+Horowitz p155
        m.vt = -4.0;
        m.beta = 0.00125;
        let b = m.b.clone();
        let mut diode = Diode::new();
        diode.setup_for_default_model();
        JfetElm {
            b,
            m,
            diode,
            gate_current: 0.0,
            curcountg: 0.0,
            curcounts: 0.0,
            curcountd: 0.0,
            src: [Pt::new(0, 0); 3],
            drn: [Pt::new(0, 0); 3],
            gate_pt: Pt::new(0, 0),
            gate_poly: Vec::new(),
            arrow_poly: Vec::new(),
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
        // Java JfetElm defaults (not the MOSFET ones)
        let vt = toks.next_f64().unwrap_or(-4.0);
        let beta = toks.next_f64().unwrap_or(0.00125);
        let mut b = ElmBase::from_dump(x, y, x2, y2, f, 3);
        b.no_diagonal = true;
        let mut m = MosfetElm::new(x, y, f & FLAG_PNP != 0);
        m.b.flags = f & !FLAG_BODY_DIODE;
        m.vt = vt;
        m.beta = beta;
        let mut diode = Diode::new();
        diode.setup_for_default_model();
        JfetElm {
            b,
            m,
            diode,
            gate_current: 0.0,
            curcountg: 0.0,
            curcounts: 0.0,
            curcountd: 0.0,
            src: [Pt::new(0, 0); 3],
            drn: [Pt::new(0, 0); 3],
            gate_pt: Pt::new(0, 0),
            gate_poly: Vec::new(),
            arrow_poly: Vec::new(),
        }
    }
}

impl CircuitElm for JfetElm {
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
        if self.m.pnp == -1 {
            ElmKind::PJfet
        } else {
            ElmKind::NJfet
        }
    }
    fn dump_type(&self) -> u32 {
        b'j' as u32
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {}",
            crate::dump::fmt_f64(self.m.vt),
            crate::dump::fmt_f64(self.m.beta)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        3
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        true
    }
    fn can_view_in_scope(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.m.reset();
        self.diode.reset();
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
    }

    // keep the wrapped mosfet's node/voltage arrays in sync
    fn set_node(&mut self, p: usize, n: usize) {
        self.b.nodes[p] = n;
        self.m.b.nodes[p] = n;
    }
    fn set_node_voltage(&mut self, n: usize, v: f64) {
        self.b.volts[n] = v;
        self.m.b.volts[n] = v;
        self.calculate_current();
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.m.stamp(cx);
        let nodes = self.b.nodes.clone();
        if self.m.pnp < 0 {
            self.diode.stamp(cx, nodes[1], nodes[0]);
        } else {
            self.diode.stamp(cx, nodes[0], nodes[1]);
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.m.do_step(cx);
        let vd = self.m.pnp as f64 * (self.b.volts[0] - self.b.volts[1]);
        self.diode.do_step(cx, vd);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        self.m.step_finished(cx);
    }

    fn calculate_current(&mut self) {
        let vd = self.m.pnp as f64 * (self.b.volts[0] - self.b.volts[1]);
        self.gate_current = self.m.pnp as f64 * self.diode.calculate_current(vd);
    }

    fn get_current(&self) -> f64 {
        self.m.ids
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[2] - self.b.volts[1]
    }
    fn get_power(&self) -> f64 {
        self.m.get_power()
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            -self.gate_current
        } else if n == 1 {
            self.gate_current + self.m.ids
        } else {
            -self.m.ids
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        // find the coordinates of the various points we need to draw the JFET
        let hs = 16.0;
        let hs2 = hs * self.b.dsign as f64;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        (self.src[0], self.drn[0]) = interp_point2(p1, p2, 1.0, -hs2);
        (self.src[1], self.drn[1]) = interp_point2(p1, p2, 1.0, -hs2 / 2.0);
        (self.src[2], self.drn[2]) = interp_point2(p1, p2, 1.0 - 10.0 / dn, -hs2 / 2.0);

        self.gate_pt = interp_point(p1, p2, 1.0 - 14.0 / dn);

        let (ra0, ra1) = interp_point2(p1, p2, 1.0 - 13.0 / dn, hs);
        let (ra2, ra3) = interp_point2(p1, p2, 1.0 - 10.0 / dn, hs);
        self.gate_poly = vec![ra0, ra1, ra3, ra2];
        self.arrow_poly = if self.m.pnp == -1 {
            let x = interp_point(self.gate_pt, p1, 18.0 / dn);
            calc_arrow(self.gate_pt, x, 8.0, 3.0)
        } else {
            calc_arrow(p1, self.gate_pt, 8.0, 3.0)
        };
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 1 {
            self.src[0]
        } else {
            self.drn[0]
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 16.0);
        self.set_voltage_color(g, self.b.volts[1]);
        draw_thick_line(g, self.src[0], self.src[1]);
        draw_thick_line(g, self.src[1], self.src[2]);
        self.set_voltage_color(g, self.b.volts[2]);
        draw_thick_line(g, self.drn[0], self.drn[1]);
        draw_thick_line(g, self.drn[1], self.drn[2]);
        self.set_voltage_color(g, self.b.volts[0]);
        draw_thick_line(g, p1, self.gate_pt);
        let ap = self.arrow_poly.clone();
        g.g.fill_polygon(&ap);
        self.set_power_color(g);
        let gp = self.gate_poly.clone();
        g.g.fill_polygon(&gp);
        self.curcountd = self.update_dot_count_cur(g, -self.m.ids, self.curcountd);
        self.curcountg = self.update_dot_count_cur(g, self.gate_current, self.curcountg);
        self.curcounts =
            self.update_dot_count_cur(g, -self.gate_current - self.m.ids, self.curcounts);
        if self.curcountd != 0.0 || self.curcounts != 0.0 {
            self.draw_dots(g, self.src[0], self.src[1], self.curcounts);
            self.draw_dots(g, self.src[1], self.src[2], self.curcounts + 8.0);
            self.draw_dots(g, self.drn[0], self.drn[1], -self.curcountd);
            self.draw_dots(g, self.drn[1], self.drn[2], -(self.curcountd + 8.0));
            self.draw_dots(g, p1, self.gate_pt, self.curcountg);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        // Java getFetInfo(arr, "JFET")
        let pnp = self.m.pnp;
        arr.push(format!(
            "{}JFET (Vt={}, β={})",
            if pnp == -1 { "p-" } else { "n-" },
            get_voltage_text(pnp as f64 * self.m.vt),
            self.m.beta
        ));
        arr.push(format!(
            "{} = {}",
            if pnp == 1 { "Ids" } else { "Isd" },
            get_current_text(self.m.ids)
        ));
        arr.push(format!(
            "Vgs = {}",
            get_voltage_text(self.b.volts[0] - self.b.volts[if pnp == -1 { 2 } else { 1 }])
        ));
        arr.push(format!(
            "{} = {}",
            if pnp == 1 { "Vds" } else { "Vsd" },
            get_voltage_text(self.b.volts[2] - self.b.volts[1])
        ));
        arr.push(match self.m.mode {
            0 => "off".to_string(),
            1 => "linear".to_string(),
            _ => "saturation".to_string(),
        });
        arr.push(format!(
            "gm = {}",
            super::get_unit_text(self.m.gm, "A/V")
        ));
        arr.push(format!(
            "P = {}",
            super::get_unit_text(self.get_power(), "W")
        ));
    }

    fn get_scope_text(&self) -> String {
        format!(
            "{}JFET",
            if self.m.pnp == -1 { "p-" } else { "n-" }
        )
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value(
                "Threshold Voltage",
                self.m.pnp as f64 * self.m.vt,
            ))
        } else if n == 1 {
            Some(EditInfo::value("Beta", self.m.beta))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                self.m.vt = self.m.pnp as f64 * *x;
            }
        } else if n == 1 {
            if let EditValue::Num(x) = v {
                if *x > 0.0 {
                    self.m.beta = *x;
                }
            }
        }
        false
    }
}

// NJfetElm/PJfetElm: thin wrappers that only change kind() and construction.
macro_rules! jfet_wrapper {
    ($name:ident, $kind:expr, $pnp:expr) => {
        pub struct $name(pub JfetElm);

        impl $name {
            pub fn new(x: i32, y: i32) -> Self {
                $name(JfetElm::new(x, y, $pnp))
            }
            pub fn from_dump(
                x: i32,
                y: i32,
                x2: i32,
                y2: i32,
                f: u32,
                toks: &mut crate::dump::Toks,
            ) -> Self {
                $name(JfetElm::from_dump(x, y, x2, y2, f, toks))
            }
        }

        impl CircuitElm for $name {
            fn base(&self) -> &ElmBase {
                self.0.base()
            }
            fn base_mut(&mut self) -> &mut ElmBase {
                self.0.base_mut()
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
            fn kind(&self) -> ElmKind {
                $kind
            }
            fn dump_type(&self) -> u32 {
                self.0.dump_type()
            }
            fn dump_extra(&self) -> String {
                self.0.dump_extra()
            }
            fn default_flags(&self) -> u32 {
                self.0.default_flags()
            }
            fn dump_flags(&self) -> u32 {
                self.0.dump_flags()
            }
            fn non_linear(&self) -> bool {
                self.0.non_linear()
            }
            fn post_count(&self) -> usize {
                self.0.post_count()
            }
            fn internal_node_count(&self) -> usize {
                self.0.internal_node_count()
            }
            fn voltage_source_count(&self) -> usize {
                self.0.voltage_source_count()
            }
            fn set_voltage_source(&mut self, n: usize, v: usize) {
                self.0.set_voltage_source(n, v)
            }
            fn set_node(&mut self, p: usize, n: usize) {
                self.0.set_node(p, n)
            }
            fn get_connection(&self, n1: usize, n2: usize) -> bool {
                self.0.get_connection(n1, n2)
            }
            fn connection_node_count(&self) -> usize {
                self.0.connection_node_count()
            }
            fn connection_node(&self, n: usize) -> usize {
                self.0.connection_node(n)
            }
            fn has_ground_connection(&self, n: usize) -> bool {
                self.0.has_ground_connection(n)
            }
            fn is_wire(&self) -> bool {
                self.0.is_wire()
            }
            fn is_graphic(&self) -> bool {
                self.0.is_graphic()
            }
            fn stamp(&mut self, cx: &mut Cx) {
                self.0.stamp(cx)
            }
            fn start_iteration(&mut self, cx: &mut Cx) {
                self.0.start_iteration(cx)
            }
            fn do_step(&mut self, cx: &mut Cx) {
                self.0.do_step(cx)
            }
            fn step_finished(&mut self, cx: &mut Cx) {
                self.0.step_finished(cx)
            }
            fn set_current(&mut self, vn: usize, c: f64) {
                self.0.set_current(vn, c)
            }
            fn get_current(&self) -> f64 {
                self.0.get_current()
            }
            fn calculate_current(&mut self) {
                self.0.calculate_current()
            }
            fn set_node_voltage(&mut self, n: usize, v: f64) {
                self.0.set_node_voltage(n, v)
            }
            fn get_voltage_diff(&self) -> f64 {
                self.0.get_voltage_diff()
            }
            fn get_power(&self) -> f64 {
                self.0.get_power()
            }
            fn get_current_into_node(&self, n: usize) -> f64 {
                self.0.get_current_into_node(n)
            }
            fn reset(&mut self) {
                self.0.reset()
            }
            fn update_models(&mut self) {
                self.0.update_models()
            }
            fn set_broken(&mut self, b: bool) {
                self.0.set_broken(b)
            }
            fn shorted(&mut self) {
                self.0.shorted()
            }
            fn get_post(&self, n: usize) -> Pt {
                self.0.get_post(n)
            }
            fn get_node_at_point(&self, xp: i32, yp: i32) -> usize {
                self.0.get_node_at_point(xp, yp)
            }
            fn set_points(&mut self) {
                self.0.set_points()
            }
            fn draw(&mut self, g: &mut DrawCtx) {
                self.0.draw(g)
            }
            fn get_info(&self, arr: &mut Vec<String>) {
                self.0.get_info(arr)
            }
            fn get_scope_text(&self) -> String {
                self.0.get_scope_text()
            }
            fn get_scope_value(&self, x: usize) -> f64 {
                self.0.get_scope_value(x)
            }
            fn get_scope_units(&self, x: usize) -> usize {
                self.0.get_scope_units(x)
            }
            fn can_view_in_scope(&self) -> bool {
                self.0.can_view_in_scope()
            }
            fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
                self.0.get_edit_info(n)
            }
            fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
                self.0.set_edit_value(n, v)
            }
            fn dump_model(
                &mut self,
                models: &mut crate::elm::models::ModelRegistry,
            ) -> Option<String> {
                self.0.dump_model(models)
            }
        }
    };
}

jfet_wrapper!(NJfetElm, ElmKind::NJfet, false);
jfet_wrapper!(PJfetElm, ElmKind::PJfet, true);
