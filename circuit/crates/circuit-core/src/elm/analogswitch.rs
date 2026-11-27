//! AnalogSwitchElm / AnalogSwitch2Elm, port of AnalogSwitchElm.java, AnalogSwitch2Elm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point2, interp_point_off, Grid, Pt};

pub const FLAG_INVERT: u32 = 1;

pub struct AnalogSwitchElm {
    pub b: ElmBase,
    pub r_on: f64,
    pub r_off: f64,
    pub resistance: f64,
    pub open: bool,
    ps: Pt,
    point3: Pt,
    lead3: Pt,
}

impl AnalogSwitchElm {
    pub fn new(x: i32, y: i32) -> Self {
        AnalogSwitchElm {
            b: ElmBase::new(x, y, 0, 3),
            r_on: 20.0,
            r_off: 1e10,
            resistance: 20.0,
            open: false,
            ps: Pt::new(0, 0),
            point3: Pt::new(0, 0),
            lead3: Pt::new(0, 0),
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
        let mut e = AnalogSwitchElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 3);
        if let Some(v) = toks.next_f64() {
            e.r_on = v;
        }
        if let Some(v) = toks.next_f64() {
            e.r_off = v;
        }
        e.resistance = e.r_on;
        e.set_points();
        e
    }

    fn read_resistances(
        r_on: &mut f64,
        r_off: &mut f64,
        toks: &mut crate::dump::Toks,
    ) {
        if let Some(v) = toks.next_f64() {
            *r_on = v;
        }
        if let Some(v) = toks.next_f64() {
            *r_off = v;
        }
    }

    fn drag_impl(&mut self, xx: i32, yy: i32, grid: &Grid) {
        let mut xx = grid.snap(xx);
        let mut yy = grid.snap(yy);
        let (x, y) = (self.b.x, self.b.y);
        if (x - xx).abs() < (y - yy).abs() {
            xx = x;
        } else {
            yy = y;
        }
        let q1 = (x - xx).abs() + (y - yy).abs();
        let q2 = (q1 / 2) % grid.size;
        if q2 != 0 {
            return;
        }
        self.b.x2 = xx;
        self.b.y2 = yy;
        self.set_points();
    }
}

impl CircuitElm for AnalogSwitchElm {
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
        ElmKind::AnalogSwitch
    }
    fn dump_type(&self) -> u32 {
        159
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!("{} {}", fmt_f64(self.r_on), fmt_f64(self.r_off))
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        3
    }
    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 1 {
            self.b.point2
        } else {
            self.point3
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        n1 != 2 && n2 != 2
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
        let openhs = 16.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.point3 = interp_point_off(p1, p2, 0.5, openhs);
        self.lead3 = interp_point_off(p1, p2, 0.5, openhs / 2.0);
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        self.drag_impl(xx, yy, grid);
    }

    fn calculate_current(&mut self) {
        self.b.current = (self.b.volts[0] - self.b.volts[1]) / self.resistance;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.open = self.b.volts[2] < 2.5;
        if self.b.flags & FLAG_INVERT != 0 {
            self.open = !self.open;
        }
        self.resistance = if self.open { self.r_off } else { self.r_on };
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_resistor(n0, n1, self.resistance);
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 2 {
            0.0
        } else if n == 0 {
            -self.b.current
        } else {
            self.b.current
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let openhs = 16.0;
        let hs = if self.open { openhs } else { 0.0 };
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, openhs);
        self.draw_2_leads(g);
        g.g.set_color(g.light_gray_color());
        self.ps = interp_point_off(self.b.lead1, self.b.lead2, 1.0, -hs);
        draw_thick_line(g, self.b.lead1, self.ps);
        self.set_voltage_color(g, self.b.volts[2]);
        draw_thick_line(g, self.point3, self.lead3);
        if !self.open {
            self.do_dots(g);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("analog switch".to_string());
        arr.push(if self.open { "open".to_string() } else { "closed".to_string() });
        arr.push(format!(
            "Vd = {}",
            crate::unitfmt::get_voltage_d_text(self.get_voltage_diff())
        ));
        arr.push(format!(
            "I = {}",
            crate::unitfmt::get_current_d_text(self.get_current())
        ));
        arr.push(format!(
            "Vc = {}",
            crate::unitfmt::get_voltage_text(self.b.volts[2])
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::checkbox(
                "Normally closed",
                self.b.flags & FLAG_INVERT != 0,
            )),
            1 => Some(EditInfo::value("On Resistance (ohms)", self.r_on)),
            2 => Some(EditInfo::value("Off Resistance (ohms)", self.r_off)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Bool(on)) => {
                if *on {
                    self.b.flags |= FLAG_INVERT;
                } else {
                    self.b.flags &= !FLAG_INVERT;
                }
            }
            (1, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.r_on = *x;
                }
            }
            (2, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.r_off = *x;
                }
            }
            _ => {}
        }
        false
    }
}

pub struct AnalogSwitch2Elm {
    pub b: ElmBase,
    pub r_on: f64,
    pub r_off: f64,
    pub open: bool,
    swposts: [Pt; 2],
    swpoles: [Pt; 2],
    ctl_point: Pt,
}

const OPEN_HS: f64 = 16.0;

impl AnalogSwitch2Elm {
    pub fn new(x: i32, y: i32) -> Self {
        AnalogSwitch2Elm {
            b: ElmBase::new(x, y, 0, 4),
            r_on: 20.0,
            r_off: 1e10,
            open: false,
            swposts: [Pt::new(0, 0); 2],
            swpoles: [Pt::new(0, 0); 2],
            ctl_point: Pt::new(0, 0),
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
        let mut e = AnalogSwitch2Elm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 4);
        let mut r_on = 20.0;
        let mut r_off = 1e10;
        AnalogSwitchElm::read_resistances(&mut r_on, &mut r_off, toks);
        e.r_on = r_on;
        e.r_off = r_off;
        e.set_points();
        e
    }
}

impl CircuitElm for AnalogSwitch2Elm {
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
        ElmKind::AnalogSwitch2
    }
    fn dump_type(&self) -> u32 {
        160
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!("{} {}", fmt_f64(self.r_on), fmt_f64(self.r_off))
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        4
    }
    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 3 {
            self.ctl_point
        } else {
            self.swposts[n - 1]
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        n1 != 3 && n2 != 3
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
        let (p1, p2) = (self.b.point1, self.b.point2);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        (self.swpoles[0], self.swpoles[1]) = interp_point2(l1, l2, 1.0, OPEN_HS);
        (self.swposts[0], self.swposts[1]) = interp_point2(p1, p2, 1.0, OPEN_HS);
        self.ctl_point = interp_point_off(p1, p2, 0.5, -OPEN_HS);
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        let mut tmp = AnalogSwitchElm {
            b: self.b.clone(),
            r_on: self.r_on,
            r_off: self.r_off,
            resistance: self.r_on,
            open: self.open,
            ps: Pt::new(0, 0),
            point3: Pt::new(0, 0),
            lead3: Pt::new(0, 0),
        };
        tmp.drag_impl(xx, yy, grid);
        self.b = tmp.b;
        self.set_points();
    }

    fn calculate_current(&mut self) {
        if self.open {
            self.b.current = (self.b.volts[0] - self.b.volts[2]) / self.r_on;
        } else {
            self.b.current = (self.b.volts[0] - self.b.volts[1]) / self.r_on;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
        cx.stamp_non_linear(self.b.nodes[2]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.open = self.b.volts[3] < 2.5;
        if self.b.flags & FLAG_INVERT != 0 {
            self.open = !self.open;
        }
        let (n0, n1, n2) = (self.b.nodes[0], self.b.nodes[1], self.b.nodes[2]);
        if self.open {
            cx.stamp_resistor(n0, n2, self.r_on);
            cx.stamp_resistor(n0, n1, self.r_off);
        } else {
            cx.stamp_resistor(n0, n1, self.r_on);
            cx.stamp_resistor(n0, n2, self.r_off);
        }
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            return -self.b.current;
        }
        let position = if self.open { 1 } else { 0 };
        if n == position + 1 {
            self.b.current
        } else {
            0.0
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, OPEN_HS);

        // draw first lead
        self.set_voltage_color(g, self.b.volts[0]);
        draw_thick_line(g, p1, self.b.lead1);

        // draw second lead
        self.set_voltage_color(g, self.b.volts[1]);
        draw_thick_line(g, self.swpoles[0], self.swposts[0]);

        // draw third lead
        self.set_voltage_color(g, self.b.volts[2]);
        draw_thick_line(g, self.swpoles[1], self.swposts[1]);

        // draw switch arm
        g.g.set_color(g.light_gray_color());
        let position = if self.open { 1 } else { 0 };
        draw_thick_line(g, self.b.lead1, self.swpoles[position]);

        self.update_dot_count(g);
        let cc = self.b.cur_count;
        let (pole, post) = (self.swpoles[position], self.swposts[position]);
        let l1 = self.b.lead1;
        self.draw_dots(g, p1, l1, cc);
        self.draw_dots(g, pole, post, cc);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("analog switch (SPDT)".to_string());
        arr.push(format!(
            "I = {}",
            crate::unitfmt::get_current_d_text(self.get_current())
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::checkbox(
                "Normally closed",
                self.b.flags & FLAG_INVERT != 0,
            )),
            1 => Some(EditInfo::value("On Resistance (ohms)", self.r_on)),
            2 => Some(EditInfo::value("Off Resistance (ohms)", self.r_off)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Bool(on)) => {
                if *on {
                    self.b.flags |= FLAG_INVERT;
                } else {
                    self.b.flags &= !FLAG_INVERT;
                }
            }
            (1, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.r_on = *x;
                }
            }
            (2, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.r_off = *x;
                }
            }
            _ => {}
        }
        false
    }
}
