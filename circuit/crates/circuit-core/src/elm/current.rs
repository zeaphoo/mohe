//! CurrentElm, port of CurrentElm.java.

use super::{calc_arrow, draw_thick_circle, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};

pub struct CurrentElm {
    pub b: ElmBase,
    pub current_value: f64,
    pub broken: bool,
    ashaft1: Pt,
    ashaft2: Pt,
    center: Pt,
    arrow: Vec<Pt>,
}

impl CurrentElm {
    pub fn new(x: i32, y: i32) -> Self {
        CurrentElm {
            b: ElmBase::new(x, y, 0, 2),
            current_value: 0.01,
            broken: false,
            ashaft1: Pt::new(0, 0),
            ashaft2: Pt::new(0, 0),
            center: Pt::new(0, 0),
            arrow: Vec::new(),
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
        let mut e = CurrentElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.current_value = toks.next_f64().unwrap_or(0.01);
        e.set_points();
        e
    }
}

impl CircuitElm for CurrentElm {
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
        ElmKind::Current
    }
    fn dump_type(&self) -> u32 {
        b'i' as u32
    }
    fn dump_extra(&self) -> String {
        crate::dump::fmt_f64(self.current_value)
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(26.0);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        self.ashaft1 = interp_point(l1, l2, 0.25);
        self.ashaft2 = interp_point(l1, l2, 0.6);
        self.center = interp_point(l1, l2, 0.5);
        let p2 = interp_point(l1, l2, 0.75);
        self.arrow = calc_arrow(self.center, p2, 4.0, 4.0);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        if self.broken {
            // no current path; stamping a current source would cause a matrix error
            cx.stamp_resistor(n0, n1, 1e8);
            self.b.current = 0.0;
        } else {
            cx.stamp_current_source(n0, n1, self.current_value);
            self.b.current = self.current_value;
        }
    }

    fn set_broken(&mut self, b: bool) {
        self.broken = b;
    }

    fn get_power(&self) -> f64 {
        -self.get_voltage_diff() * self.b.current
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[1] - self.b.volts[0]
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let cr = 12.0;
        self.draw_2_leads(g);
        let vm = (self.b.volts[0] + self.b.volts[1]) / 2.0;
        self.set_voltage_color(g, vm);
        self.set_power_color(g);
        draw_thick_circle(g, self.center.x, self.center.y, cr);
        draw_thick_line(g, self.ashaft1, self.ashaft2);
        g.g.fill_polygon(&self.arrow);
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, cr);
        self.do_dots(g);
        if g.show_values && self.b.current != 0.0 {
            let s = super::get_short_unit_text(self.b.current, "A");
            if self.b.dx == 0 || self.b.dy == 0 {
                self.draw_values(g, &s, cr);
            }
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("current source".to_string());
        self.get_basic_info(arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("Current (A)", self.current_value))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                self.current_value = *x;
            }
        }
        false
    }
}
