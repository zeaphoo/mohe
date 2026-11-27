//! TriacElm, port of TriacElm.java.
//! 3 posts (MT2=0, MT1=1, gate=2), 1 internal node (3).
//! MT1/MT2 order (1/0) so MT1 draws at the bottom when drawn top-to-bottom.

use super::diode::Diode;
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point2, interp_point_off, sign, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

const MT1NODE: usize = 1;
const MT2NODE: usize = 0;
const GNODE: usize = 2;
const MTINODE: usize = 3;

pub struct TriacElm {
    pub b: ElmBase,
    diode03: Diode,
    diode30: Diode,
    pub state: bool,
    pub i1: f64,
    pub i2: f64,
    pub ig: f64,
    curcount_1: f64,
    curcount_2: f64,
    curcount_g: f64,
    pub cresistance: f64,
    pub trigger_i: f64,
    pub holding_i: f64,
    aresistance: f64,
    plate1: (Pt, Pt),
    plate2: (Pt, Pt),
    arrows: [Vec<Pt>; 2],
    gate: (Pt, Pt),
}

impl TriacElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = TriacElm::blank(ElmBase::new(x, y, 0, 4));
        e.setup();
        e
    }

    fn blank(b: ElmBase) -> Self {
        TriacElm {
            b,
            diode03: Diode::new(),
            diode30: Diode::new(),
            state: false,
            i1: 0.0,
            i2: 0.0,
            ig: 0.0,
            curcount_1: 0.0,
            curcount_2: 0.0,
            curcount_g: 0.0,
            cresistance: 100.0,
            trigger_i: 0.01,
            holding_i: 0.0082,
            aresistance: 10e5,
            plate1: (Pt::new(0, 0), Pt::new(0, 0)),
            plate2: (Pt::new(0, 0), Pt::new(0, 0)),
            arrows: [Vec::new(), Vec::new()],
            gate: (Pt::new(0, 0), Pt::new(0, 0)),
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
        let mut e = TriacElm::blank(ElmBase::from_dump(x, y, x2, y2, f, 4));
        e.trigger_i = toks.next_f64().unwrap_or(0.01);
        e.holding_i = toks.next_f64().unwrap_or(0.0082);
        e.cresistance = toks.next_f64().unwrap_or(100.0);
        e.state = toks.next_str().map(|s| s == "true").unwrap_or(false);
        e.setup();
        e
    }

    fn setup(&mut self) {
        self.diode03.setup_for_default_model();
        self.diode30.setup_for_default_model();
    }
}

impl CircuitElm for TriacElm {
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
        ElmKind::Triac
    }
    fn dump_type(&self) -> u32 {
        206
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {}",
            fmt_f64(self.trigger_i),
            fmt_f64(self.holding_i),
            fmt_f64(self.cresistance),
            self.state
        )
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        3
    }
    fn internal_node_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[MT2NODE] - self.b.volts[MT1NODE]
    }
    fn get_current(&self) -> f64 {
        self.i2
    }
    fn get_power(&self) -> f64 {
        (self.b.volts[MT2NODE] - self.b.volts[MT1NODE]) * self.i2
            + (self.b.volts[GNODE] - self.b.volts[MT1NODE]) * self.ig
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            -self.i2
        } else if n == 1 {
            -self.i1
        } else {
            -self.ig
        }
    }
    fn can_view_in_scope(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.b.volts[MT1NODE] = 0.0;
        self.b.volts[MT2NODE] = 0.0;
        self.b.volts[GNODE] = 0.0;
        self.diode03.reset();
        self.diode30.reset();
        self.curcount_1 = 0.0;
        self.curcount_2 = 0.0;
        self.curcount_g = 0.0;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let mut dir;
        if self.b.dx.abs() > self.b.dy.abs() {
            dir = -sign(self.b.dx) * sign(self.b.dy);
            self.b.dn = self.b.dx.abs() as f64;
            self.b.point2.y = self.b.y;
        } else {
            dir = sign(self.b.dy) * sign(self.b.dx);
            self.b.dn = self.b.dy.abs() as f64;
            self.b.point2.x = self.b.x;
        }
        if dir == 0 {
            dir = 1;
        }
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

        // gate lead; Java uses sim.gridSize (16, or 8 with small grid)
        let leadlen = (self.b.dn - 16.0) / 2.0;
        let gatelen = (16.0 + leadlen % 16.0) as i32;
        if leadlen < gatelen as f64 {
            self.b.x2 = self.b.x;
            self.b.y2 = self.b.y;
            return;
        }
        let f = gatelen as f64 / leadlen;
        let p2 = self.b.point2;
        self.gate = (
            interp_point_off(l2, p2, f, gatelen as f64 * dir as f64),
            interp_point_off(l2, p2, f, 32.0 * dir as f64),
        );
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 1 {
            self.b.point2
        } else {
            self.gate.1
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[MT1NODE]);
        cx.stamp_non_linear(self.b.nodes[MT2NODE]);
        cx.stamp_non_linear(self.b.nodes[GNODE]);
        cx.stamp_non_linear(self.b.nodes[MTINODE]);
        cx.stamp_resistor(self.b.nodes[GNODE], self.b.nodes[MT1NODE], self.cresistance);
        self.diode03
            .stamp(cx, self.b.nodes[MT2NODE], self.b.nodes[MTINODE]);
        self.diode30
            .stamp(cx, self.b.nodes[MTINODE], self.b.nodes[MT2NODE]);
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        if self.i2.abs() < self.holding_i {
            self.state = false;
        }
        if self.ig.abs() > self.trigger_i {
            self.state = true;
        }
        self.aresistance = if self.state { 0.01 } else { 10e5 };
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.diode03
            .do_step(cx, self.b.volts[MT2NODE] - self.b.volts[MTINODE]);
        self.diode30
            .do_step(cx, self.b.volts[MTINODE] - self.b.volts[MT2NODE]);
        cx.stamp_resistor(self.b.nodes[MTINODE], self.b.nodes[MT1NODE], self.aresistance);
    }

    fn calculate_current(&mut self) {
        self.i2 = (self.b.volts[MTINODE] - self.b.volts[MT1NODE]) / self.aresistance;
        self.ig = -(self.b.volts[MT1NODE] - self.b.volts[GNODE]) / self.cresistance;
        self.i1 = -self.i2 - self.ig;
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let v1 = self.b.volts[0];
        let v2 = self.b.volts[1];
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 6.0);
        self.b.adjust_bbox(self.gate.0.x, self.gate.0.y, self.gate.1.x, self.gate.1.y);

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
        self.set_voltage_color(g, self.b.volts[GNODE]);
        draw_thick_line(g, self.b.lead2, self.gate.0);
        draw_thick_line(g, self.gate.0, self.gate.1);

        if !g.drag_elm_active {
            self.curcount_1 = self.update_dot_count_cur(g, self.i1, self.curcount_1);
            self.curcount_2 = self.update_dot_count_cur(g, self.i2, self.curcount_2);
            self.curcount_g = self.update_dot_count_cur(g, self.ig, self.curcount_g);
            let l2 = self.b.lead2;
            self.draw_dots(g, self.b.point1, l2, self.curcount_2);
            self.draw_dots(g, self.b.point2, l2, self.curcount_1);
            self.draw_dots(g, self.gate.1, self.gate.0, self.curcount_g);
            self.draw_dots(
                g,
                self.gate.0,
                l2,
                self.curcount_g + distance(self.gate.1, self.gate.0),
            );
        }

        if (self.needs_highlight() || g.drag_elm_active)
            && self.b.point1.x == self.b.point2.x
            && self.b.point2.y > self.b.point1.y
        {
            g.g.set_color(g.white_color());
            let ds = sign(self.b.dx);
            let sz = g.font_size;
            let l2 = self.b.lead2;
            let l1 = self.b.lead1;
            g.g.text(
                "MT1",
                (l2.x + if ds < 0 { 5 } else { -30 }) as f64,
                (l2.y + 12) as f64,
                sz,
            );
            g.g.text("MT2", (l1.x + 5) as f64, (l1.y - 4) as f64, sz);
            g.g.text(
                "G",
                self.gate.0.x as f64,
                (self.gate.0.y + 12) as f64,
                sz,
            );
        }

        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("TRIAC".to_string());
        arr.push(if self.state { "on" } else { "off" }.to_string());
        arr.push(format!(
            "Vmt2mt1 = {}",
            get_voltage_text(self.b.volts[MT2NODE] - self.b.volts[MT1NODE])
        ));
        arr.push(format!("Imt1 = {}", get_current_text(self.i1)));
        arr.push(format!("Imt2 = {}", get_current_text(self.i2)));
        arr.push(format!("Ig = {}", get_current_text(self.ig)));
        arr.push(format!(
            "P = {}",
            super::get_unit_text(self.get_power(), "W")
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("Trigger Current (A)", self.trigger_i))
        } else if n == 1 {
            Some(EditInfo::value("Holding Current (A)", self.holding_i))
        } else if n == 2 {
            Some(EditInfo::value("Gate-MT1 Resistance (ohms)", self.cresistance))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if *x > 0.0 {
                match n {
                    0 => self.trigger_i = *x,
                    1 => self.holding_i = *x,
                    2 => self.cresistance = *x,
                    _ => {}
                }
            }
        }
        false
    }
}
