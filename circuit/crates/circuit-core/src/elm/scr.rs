//! SCRElm, port of SCRElm.java (silicon-controlled rectifier).
//! 3 posts (anode=0, cathode=1, gate=2), 1 internal node (3).
//! Model: variable resistor from anode to internal node, diode from
//! internal node to cathode, gresistance from gate to cathode.

use super::diode::Diode;
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point2, interp_point_off, sign, Grid, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub const FLAG_GATE_FIX: u32 = 1;

const ANODE: usize = 0;
const CNODE: usize = 1;
const GNODE: usize = 2;
const INODE: usize = 3;

pub struct SCRElm {
    pub b: ElmBase,
    pub diode: Diode,
    pub ia: f64,
    pub ic: f64,
    pub ig: f64,
    curcount_a: f64,
    curcount_c: f64,
    curcount_g: f64,
    lastvac: f64,
    lastvag: f64,
    pub gresistance: f64,
    pub trigger_i: f64,
    pub holding_i: f64,
    aresistance: f64,
    poly: Vec<Pt>,
    cathode: (Pt, Pt),
    gate: (Pt, Pt),
}

impl SCRElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = SCRElm::blank(ElmBase::new(x, y, FLAG_GATE_FIX, 4));
        e.setup();
        e
    }

    fn blank(b: ElmBase) -> Self {
        SCRElm {
            b,
            diode: Diode::new(),
            ia: 0.0,
            ic: 0.0,
            ig: 0.0,
            curcount_a: 0.0,
            curcount_c: 0.0,
            curcount_g: 0.0,
            lastvac: 0.0,
            lastvag: 0.0,
            gresistance: 50.0,
            trigger_i: 0.01,
            holding_i: 0.0082,
            aresistance: 0.0,
            poly: Vec::new(),
            cathode: (Pt::new(0, 0), Pt::new(0, 0)),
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
        let mut e = SCRElm::blank(ElmBase::from_dump(x, y, x2, y2, f, 4));
        e.lastvac = toks.next_f64().unwrap_or(0.0);
        e.lastvag = toks.next_f64().unwrap_or(0.0);
        e.b.volts[ANODE] = 0.0;
        e.b.volts[CNODE] = -e.lastvac;
        e.b.volts[GNODE] = -e.lastvag;
        e.trigger_i = toks.next_f64().unwrap_or(0.01);
        e.holding_i = toks.next_f64().unwrap_or(0.0082);
        e.gresistance = toks.next_f64().unwrap_or(50.0);
        e.setup();
        e
    }

    fn setup(&mut self) {
        self.diode.setup_for_default_model();
    }

    fn apply_gate_fix(&self) -> bool {
        self.b.flags & FLAG_GATE_FIX != 0
    }
}

impl CircuitElm for SCRElm {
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
        ElmKind::Scr
    }
    fn dump_type(&self) -> u32 {
        177
    }
    fn default_flags(&self) -> u32 {
        FLAG_GATE_FIX
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {} {}",
            fmt_f64(self.b.volts[ANODE] - self.b.volts[CNODE]),
            fmt_f64(self.b.volts[ANODE] - self.b.volts[GNODE]),
            fmt_f64(self.trigger_i),
            fmt_f64(self.holding_i),
            fmt_f64(self.gresistance)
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
    fn get_power(&self) -> f64 {
        (self.b.volts[ANODE] - self.b.volts[GNODE]) * self.ia
            + (self.b.volts[CNODE] - self.b.volts[GNODE]) * self.ic
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == ANODE {
            -self.ia
        } else if n == CNODE {
            -self.ic
        } else {
            -self.ig
        }
    }

    fn reset(&mut self) {
        self.b.volts[ANODE] = 0.0;
        self.b.volts[CNODE] = 0.0;
        self.b.volts[GNODE] = 0.0;
        self.diode.reset();
        self.lastvag = 0.0;
        self.lastvac = 0.0;
        self.curcount_a = 0.0;
        self.curcount_c = 0.0;
        self.curcount_g = 0.0;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let mut dir;
        if self.b.dx.abs() > self.b.dy.abs() {
            dir = -sign(self.b.dx) * sign(self.b.dy);
            // correct dn (length) or else calcLeads() may get confused;
            // can't do this with old circuits or it may break them
            if self.apply_gate_fix() {
                self.b.dn = self.b.dx.abs() as f64;
            }
            self.b.point2.y = self.b.y;
        } else {
            dir = sign(self.b.dy) * sign(self.b.dx);
            if self.apply_gate_fix() {
                self.b.dn = self.b.dy.abs() as f64;
            }
            self.b.point2.x = self.b.x;
        }
        if dir == 0 {
            dir = 1;
        }
        self.b.calc_leads(16.0);
        let hs = 8.0;
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let (pa0, pa1) = interp_point2(l1, l2, 0.0, hs);
        self.cathode = interp_point2(l1, l2, 1.0, hs);
        self.poly = vec![pa0, pa1, l2];

        // gate lead; Java uses sim.gridSize (16, or 8 with small grid)
        let grid = Grid::new(16);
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
        self.gate.1.x = grid.snap(self.gate.1.x);
        self.gate.1.y = grid.snap(self.gate.1.y);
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
        cx.stamp_non_linear(self.b.nodes[ANODE]);
        cx.stamp_non_linear(self.b.nodes[CNODE]);
        cx.stamp_non_linear(self.b.nodes[GNODE]);
        cx.stamp_non_linear(self.b.nodes[INODE]);
        cx.stamp_resistor(self.b.nodes[GNODE], self.b.nodes[CNODE], self.gresistance);
        self.diode.stamp(cx, self.b.nodes[INODE], self.b.nodes[CNODE]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let vac = self.b.volts[ANODE] - self.b.volts[CNODE]; // typically negative
        let vag = self.b.volts[ANODE] - self.b.volts[GNODE]; // typically positive
        if (vac - self.lastvac).abs() > 0.01 || (vag - self.lastvag).abs() > 0.01 {
            cx.converged = false;
        }
        self.lastvac = vac;
        self.lastvag = vag;
        self.diode
            .do_step(cx, self.b.volts[INODE] - self.b.volts[CNODE]);
        let icmult = 1.0 / self.trigger_i;
        let iamult = 1.0 / self.holding_i - icmult;
        self.aresistance = if -icmult * self.ic + self.ia * iamult > 1.0 {
            0.0105
        } else {
            10e5
        };
        cx.stamp_resistor(self.b.nodes[ANODE], self.b.nodes[INODE], self.aresistance);
    }

    fn calculate_current(&mut self) {
        self.ig = (self.b.volts[GNODE] - self.b.volts[CNODE]) / self.gresistance;
        self.ia = (self.b.volts[ANODE] - self.b.volts[INODE]) / self.aresistance;
        self.ic = -self.ig - self.ia;
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 8.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        self.b.adjust_bbox(self.gate.0.x, self.gate.0.y, self.gate.1.x, self.gate.1.y);

        let v1 = self.b.volts[ANODE];
        let v2 = self.b.volts[CNODE];

        self.draw_2_leads(g);

        // draw arrow thingy
        self.set_voltage_color(g, v1);
        self.set_power_color(g);
        let poly = self.poly.clone();
        g.g.fill_polygon(&poly);

        self.set_voltage_color(g, self.b.volts[GNODE]);
        draw_thick_line(g, self.b.lead2, self.gate.0);
        draw_thick_line(g, self.gate.0, self.gate.1);

        // draw thing arrow is pointing to
        self.set_voltage_color(g, v2);
        self.set_power_color(g);
        draw_thick_line(g, self.cathode.0, self.cathode.1);

        if !g.drag_elm_active {
            self.curcount_a = self.update_dot_count_cur(g, self.ia, self.curcount_a);
            self.curcount_c = self.update_dot_count_cur(g, self.ic, self.curcount_c);
            self.curcount_g = self.update_dot_count_cur(g, self.ig, self.curcount_g);
            let l2 = self.b.lead2;
            self.draw_dots(g, self.b.point1, l2, self.curcount_a);
            self.draw_dots(g, self.b.point2, l2, self.curcount_c);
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
                "C",
                (l2.x + if ds < 0 { 5 } else { -15 }) as f64,
                (l2.y + 12) as f64,
                sz,
            );
            g.g.text("A", (l1.x + 5) as f64, (l1.y - 4) as f64, sz);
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
        arr.push("SCR".to_string());
        let vac = self.b.volts[ANODE] - self.b.volts[CNODE];
        let vag = self.b.volts[ANODE] - self.b.volts[GNODE];
        let vgc = self.b.volts[GNODE] - self.b.volts[CNODE];
        arr.push(format!("Ia = {}", get_current_text(self.ia)));
        arr.push(format!("Ig = {}", get_current_text(self.ig)));
        arr.push(format!("Vac = {}", get_voltage_text(vac)));
        arr.push(format!("Vag = {}", get_voltage_text(vag)));
        arr.push(format!("Vgc = {}", get_voltage_text(vgc)));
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
            Some(EditInfo::value("Gate Resistance (ohms)", self.gresistance))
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
                    2 => self.gresistance = *x,
                    _ => {}
                }
            }
        }
        false
    }
}
