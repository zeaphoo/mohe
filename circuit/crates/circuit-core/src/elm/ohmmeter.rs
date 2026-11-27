//! OhmMeterElm (current source that displays measured resistance),
//! port of OhmMeterElm.java (extends CurrentElm in Java).

use super::{draw_thick_circle, EditInfo, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::interp_point;
use crate::unitfmt::{get_short_unit_text, get_unit_text};

// Java Scope.VAL_R
const VAL_R: usize = 2;
const UNITS_OHMS: usize = 3;

pub struct OhmMeterElm {
    pub b: ElmBase,
    pub current_value: f64,
    pub broken: bool,
    center: crate::geom::Pt,
}

impl OhmMeterElm {
    pub fn new(x: i32, y: i32) -> Self {
        OhmMeterElm {
            b: ElmBase::new(x, y, 0, 2),
            current_value: 0.01,
            broken: false,
            center: crate::geom::Pt::new(0, 0),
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
        let current_value = toks.next_f64().unwrap_or(0.01);
        OhmMeterElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            current_value,
            broken: false,
            center: crate::geom::Pt::new(0, 0),
        }
    }
}

impl CircuitElm for OhmMeterElm {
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
        ElmKind::OhmMeter
    }
    fn dump_type(&self) -> u32 {
        216
    }
    fn dump_extra(&self) -> String {
        // Java OhmMeterElm dumps via CurrentElm.dump
        crate::dump::fmt_f64(self.current_value)
    }

    // CurrentElm behavior: current source, power negated, V = volts[1]-volts[0]
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[1] - self.b.volts[0]
    }
    fn get_power(&self) -> f64 {
        -self.get_voltage_diff() * self.b.current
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

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(26.0);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        self.center = interp_point(l1, l2, 0.5);
    }

    fn get_scope_value(&self, x: usize) -> f64 {
        if x == VAL_R {
            self.get_voltage_diff() / self.b.current
        } else if x == super::VAL_CURRENT {
            self.get_current()
        } else if x == super::VAL_POWER {
            self.get_power()
        } else {
            self.get_voltage_diff()
        }
    }
    fn get_scope_units(&self, x: usize) -> usize {
        if x == VAL_R {
            UNITS_OHMS
        } else {
            CircuitElm::get_scope_units(self, x)
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let cr = 12.0;
        self.draw_2_leads(g);
        let vm = (self.b.volts[0] + self.b.volts[1]) / 2.0;
        self.set_voltage_color(g, vm);
        self.set_power_color(g);
        draw_thick_circle(g, self.center.x, self.center.y, cr);
        let s = "\u{03a9}";
        let sz = g.font_size;
        let w = g.g.text_width(s, sz);
        g.g.text(
            s,
            self.center.x as f64 - w / 2.0,
            self.center.y as f64 + sz * 0.35,
            sz,
        );
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, cr);
        self.do_dots(g);
        if g.show_values && self.b.current != 0.0 {
            let s = get_short_unit_text(self.get_voltage_diff() / self.b.current, "\u{03a9}");
            if self.b.dx == 0 || self.b.dy == 0 {
                self.draw_values(g, &s, cr);
            }
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("ohmmeter".to_string());
        if self.b.current == 0.0 {
            arr.push("R = \u{221e}".to_string());
        } else {
            arr.push(format!(
                "R = {}",
                get_unit_text(self.get_voltage_diff() / self.b.current, "\u{03a9}")
            ));
        }
    }

    // Java OhmMeterElm has the edit info commented out
    fn get_edit_info(&self, _n: usize) -> Option<EditInfo> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::{dump_elm, Toks};

    #[test]
    fn dump_round_trip() {
        let mut toks = Toks::new("0.01");
        let e = OhmMeterElm::from_dump(112, 64, 176, 64, 0, &mut toks);
        assert!((e.current_value - 0.01).abs() < 1e-12);
        assert_eq!(dump_elm(&e), "216 112 64 176 64 0 0.01");
    }

    #[test]
    fn small_current_scientific() {
        // fmt_f64 switches to E-notation below 1e-3
        let mut toks = Toks::new("5E-4");
        let e = OhmMeterElm::from_dump(112, 64, 176, 64, 0, &mut toks);
        assert_eq!(dump_elm(&e), "216 112 64 176 64 0 5.0E-4");
    }

    #[test]
    fn new_defaults() {
        let e = OhmMeterElm::new(112, 64);
        assert_eq!(dump_elm(&e), "216 112 64 112 64 0 0.01");
    }
}
