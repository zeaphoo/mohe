//! DiacElm, port of DiacElm.java.
//! Resistor from node 0 to internal nodes 2 and 3, diodes from 2/3 to node 1.

use super::diode::Diode;
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point_off, interp_point2, Pt};

pub struct DiacElm {
    pub b: ElmBase,
    pub onresistance: f64,
    pub offresistance: f64,
    pub breakdown: f64,
    pub holdcurrent: f64,
    pub state: bool,
    diode1: Diode,
    diode2: Diode,
    plate1: (Pt, Pt),
    plate2: (Pt, Pt),
    arrows: [Vec<Pt>; 2],
}

impl DiacElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = DiacElm {
            b: ElmBase::new(x, y, 0, 4),
            onresistance: 500.0,
            offresistance: 1e8,
            breakdown: 30.0,
            holdcurrent: 0.01,
            state: false,
            diode1: Diode::new(),
            diode2: Diode::new(),
            plate1: (Pt::new(0, 0), Pt::new(0, 0)),
            plate2: (Pt::new(0, 0), Pt::new(0, 0)),
            arrows: [Vec::new(), Vec::new()],
        };
        e.create_diodes();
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
        let mut e = DiacElm::new(x, y);
        e.onresistance = toks.next_f64().unwrap_or(500.0);
        e.offresistance = toks.next_f64().unwrap_or(1e8);
        e.breakdown = toks.next_f64().unwrap_or(30.0);
        e.holdcurrent = toks.next_f64().unwrap_or(0.01);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 4);
        e.create_diodes();
        e.set_points();
        e
    }

    fn create_diodes(&mut self) {
        self.diode1.setup_for_default_model();
        self.diode2.setup_for_default_model();
    }

    fn resistance(&self) -> f64 {
        if self.state {
            self.onresistance
        } else {
            self.offresistance
        }
    }
}

impl CircuitElm for DiacElm {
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
        ElmKind::Diac
    }
    fn dump_type(&self) -> u32 {
        203
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {}",
            fmt_f64(self.onresistance),
            fmt_f64(self.offresistance),
            fmt_f64(self.breakdown),
            fmt_f64(self.holdcurrent)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn internal_node_count(&self) -> usize {
        2
    }

    fn reset(&mut self) {
        let n = self.post_count() + self.internal_node_count();
        for i in 0..self.b.volts.len().min(n) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
        self.diode1.reset();
        self.diode2.reset();
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(16.0);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        self.plate1 = interp_point2(l1, l2, 0.0, 16.0);
        self.plate2 = interp_point2(l1, l2, 1.0, 16.0);
        for i in 0..2usize {
            let sgn = -1.0 + i as f64 * 2.0;
            let p1 = interp_point_off(l1, l2, i as f64, 8.0 * sgn);
            let p2 = interp_point_off(l1, l2, 1.0 - i as f64, 16.0 * sgn);
            let p3 = interp_point_off(l1, l2, 1.0 - i as f64, 0.0);
            self.arrows[i] = vec![p1, p2, p3];
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
        self.diode1.stamp(cx, self.b.nodes[2], self.b.nodes[1]);
        self.diode2.stamp(cx, self.b.nodes[1], self.b.nodes[3]);
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        let vd = self.b.volts[0] - self.b.volts[1];
        if self.get_current().abs() < self.holdcurrent {
            self.state = false;
        }
        if vd.abs() > self.breakdown {
            self.state = true;
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let r = self.resistance();
        cx.stamp_resistor(self.b.nodes[0], self.b.nodes[2], r);
        cx.stamp_resistor(self.b.nodes[0], self.b.nodes[3], r);
        self.diode1.do_step(cx, self.b.volts[2] - self.b.volts[1]);
        self.diode2.do_step(cx, self.b.volts[1] - self.b.volts[3]);
    }

    fn calculate_current(&mut self) {
        let r = self.resistance();
        self.b.current =
            (self.b.volts[0] - self.b.volts[2]) / r + (self.b.volts[0] - self.b.volts[3]) / r;
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let v1 = self.b.volts[0];
        let v2 = self.b.volts[1];
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 6.0);
        self.draw_2_leads(g);
        self.set_voltage_color(g, v1);
        self.set_power_color(g);
        draw_thick_line(g, self.plate1.0, self.plate1.1);
        self.set_voltage_color(g, v2);
        self.set_power_color(g);
        draw_thick_line(g, self.plate2.0, self.plate2.1);
        let a0 = self.arrows[0].clone();
        g.g.fill_polygon(&a0);
        self.set_voltage_color(g, v1);
        self.set_power_color(g);
        let a1 = self.arrows[1].clone();
        g.g.fill_polygon(&a1);
        self.set_power_color(g);
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("DIAC".to_string());
        self.get_basic_info(arr);
        arr.push(if self.state { "on" } else { "off" }.to_string());
        arr.push(format!(
            "Ron = {}",
            super::get_unit_text(self.onresistance, "Ω")
        ));
        arr.push(format!(
            "Roff = {}",
            super::get_unit_text(self.offresistance, "Ω")
        ));
        arr.push(format!(
            "Vbrkdn = {}",
            super::get_unit_text(self.breakdown, "V")
        ));
        arr.push(format!(
            "Ihold = {}",
            super::get_unit_text(self.holdcurrent, "A")
        ));
        arr.push(format!(
            "P = {}",
            super::get_unit_text(self.get_power(), "W")
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("On resistance (ohms)", self.onresistance))
        } else if n == 1 {
            Some(EditInfo::value("Off resistance (ohms)", self.offresistance))
        } else if n == 2 {
            Some(EditInfo::value("Breakdown voltage (volts)", self.breakdown))
        } else if n == 3 {
            Some(EditInfo::value("Hold current (amps)", self.holdcurrent))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if *x > 0.0 {
                match n {
                    0 => self.onresistance = *x,
                    1 => self.offresistance = *x,
                    2 => self.breakdown = *x,
                    3 => self.holdcurrent = *x,
                    _ => {}
                }
            }
        }
        false
    }
}
