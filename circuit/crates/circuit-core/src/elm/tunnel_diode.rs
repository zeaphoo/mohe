//! TunnelDiodeElm, port of TunnelDiodeElm.java.

use super::{draw_thick_line, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point2, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

// Java static model parameters
const PVP: f64 = 0.1;
const PIP: f64 = 4.7e-3;
const PVV: f64 = 0.37;
const PVT: f64 = 0.026;
const PVPP: f64 = 0.525;
const PIV: f64 = 370e-6;

pub struct TunnelDiodeElm {
    pub b: ElmBase,
    lastvoltdiff: f64,
    poly: Vec<Pt>,
    cathode: [Pt; 4],
}

impl TunnelDiodeElm {
    pub fn new(x: i32, y: i32) -> Self {
        TunnelDiodeElm {
            b: ElmBase::new(x, y, 0, 2),
            lastvoltdiff: 0.0,
            poly: Vec::new(),
            cathode: [Pt::new(0, 0); 4],
        }
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        _toks: &mut crate::dump::Toks,
    ) -> Self {
        let mut e = TunnelDiodeElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.set_points();
        e
    }

    // Java limitStep: prevent voltage changes of more than 1V when iterating
    fn limit_step(vnew: f64, vold: f64) -> f64 {
        if vnew > vold + 1.0 {
            return vold + 1.0;
        }
        if vnew < vold - 1.0 {
            return vold - 1.0;
        }
        vnew
    }

    fn current_at(voltdiff: f64) -> f64 {
        let i0 = PIV * (-PVV).exp();
        PIP * (-PVPP / PVT).exp() * ((voltdiff / PVT).exp() - 1.0)
            + PIP * (voltdiff / PVP) * (1.0 - voltdiff / PVP).exp()
            + PIV * (voltdiff - PVV).exp()
            - i0
    }
}

impl CircuitElm for TunnelDiodeElm {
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
        ElmKind::TunnelDiode
    }
    fn dump_type(&self) -> u32 {
        175
    }

    fn non_linear(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.lastvoltdiff = 0.0;
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(16.0);
        let hs = 8.0;
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let (pa0, pa1) = interp_point2(l1, l2, 0.0, hs);
        let (c0, c1) = interp_point2(l1, l2, 1.0, hs);
        let (c2, c3) = interp_point2(l1, l2, 0.8, hs);
        self.cathode = [c0, c1, c2, c3];
        self.poly = vec![pa0, pa1, l2];
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let voltdiff = self.b.volts[0] - self.b.volts[1];
        if (voltdiff - self.lastvoltdiff).abs() > 0.01 {
            cx.converged = false;
        }
        let voltdiff = Self::limit_step(voltdiff, self.lastvoltdiff);
        self.lastvoltdiff = voltdiff;

        let i = Self::current_at(voltdiff);
        let geq = PIP * (-PVPP / PVT).exp() * (voltdiff / PVT).exp() / PVT
            + PIP * (1.0 - voltdiff / PVP).exp() / PVP
            - (1.0 - voltdiff / PVP).exp() * PIP * voltdiff / (PVP * PVP)
            + (voltdiff - PVV).exp() * PIV;
        let nc = i - geq * voltdiff;
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_conductance(n0, n1, geq);
        cx.stamp_current_source(n0, n1, nc);
    }

    fn calculate_current(&mut self) {
        let voltdiff = self.b.volts[0] - self.b.volts[1];
        self.b.current = Self::current_at(voltdiff);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 8.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        let (v1, v2) = (self.b.volts[0], self.b.volts[1]);
        self.draw_2_leads(g);
        // draw arrow thingy
        self.set_power_color(g);
        self.set_voltage_color(g, v1);
        let poly = self.poly.clone();
        g.g.fill_polygon(&poly);
        // draw thing arrow is pointing to
        self.set_voltage_color(g, v2);
        draw_thick_line(g, self.cathode[0], self.cathode[1]);
        draw_thick_line(g, self.cathode[2], self.cathode[0]);
        draw_thick_line(g, self.cathode[3], self.cathode[1]);
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("tunnel diode".to_string());
        arr.push(format!("I = {}", get_current_text(self.get_current())));
        arr.push(format!(
            "Vd = {}",
            get_voltage_text(self.get_voltage_diff())
        ));
        arr.push(format!(
            "P = {}",
            super::get_unit_text(self.get_power(), "W")
        ));
    }
}
