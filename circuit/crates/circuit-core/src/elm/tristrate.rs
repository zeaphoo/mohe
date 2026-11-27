//! TriStateElm, port of TriStateElm.java (dump type 180).

use std::any::Any;

use super::{draw_thick_line, draw_thick_polygon, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::fmt_f64;
use crate::geom::{interp_point, interp_point2, interp_point_off, Grid, Pt};
use crate::unitfmt::{get_current_d_text, get_voltage_d_text, get_voltage_text};

pub struct TriStateElm {
    pub b: ElmBase,
    pub r_on: f64,
    pub r_off: f64,
    pub resistance: f64,
    pub open: bool,
    point3: Pt,
    lead3: Pt,
    gate_points: [Pt; 3],
}

impl TriStateElm {
    pub fn new(x: i32, y: i32) -> Self {
        TriStateElm {
            // 3 posts + 1 internal node
            b: ElmBase::new(x, y, 0, 4),
            r_on: 0.1,
            r_off: 1e10,
            resistance: 0.1,
            open: false,
            point3: Pt::new(0, 0),
            lead3: Pt::new(0, 0),
            gate_points: [Pt::new(0, 0); 3],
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
        let mut e = TriStateElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 4);
        e.r_on = toks.next_f64().unwrap_or(0.1);
        e.r_off = toks.next_f64().unwrap_or(1e10);
        e.resistance = e.r_on;
        e.set_points();
        e
    }
}

impl CircuitElm for TriStateElm {
    fn base(&self) -> &ElmBase {
        &self.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::TriState
    }
    fn dump_type(&self) -> u32 {
        180
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", fmt_f64(self.r_on), fmt_f64(self.r_off))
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
    fn voltage_source_count(&self) -> usize {
        1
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
    // no current path through the input, but an indirect path through the
    // output to ground (Java comment)
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        n1 == 1
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 1 {
            self.b.current
        } else {
            0.0
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
        let hs = 16;
        let mut ww = 16;
        if (ww as f64) > self.b.dn / 2.0 {
            ww = (self.b.dn / 2.0) as i32;
        }
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let (p1, p2) = (self.b.point1, self.b.point2);
        let (t0, t1) = interp_point2(l1, l2, 0.0, (hs + 2) as f64);
        self.gate_points = [
            t0,
            t1,
            interp_point(p1, p2, 0.5 + (ww - 2) as f64 / self.b.dn),
        ];
        self.point3 = interp_point_off(p1, p2, 0.5, -(hs as f64));
        self.lead3 = interp_point_off(p1, p2, 0.5, -(hs as f64) / 2.0);
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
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

    fn calculate_current(&mut self) {
        self.b.current = (self.b.volts[0] - self.b.volts[1]) / self.resistance;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (n3, n1) = (self.b.nodes[3], self.b.nodes[1]);
        cx.stamp_voltage_source_var(0, n3, self.b.volt_source);
        cx.stamp_non_linear(n3);
        cx.stamp_non_linear(n1);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.open = self.b.volts[2] < 2.5;
        self.resistance = if self.open { self.r_off } else { self.r_on };
        let (n3, n1) = (self.b.nodes[3], self.b.nodes[1]);
        cx.stamp_resistor(n3, n1, self.resistance);
        let v = if self.b.volts[0] > 2.5 { 5.0 } else { 0.0 };
        cx.update_voltage_source(0, n3, self.b.volt_source, v);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 16.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        self.draw_2_leads(g);
        g.g.set_color(g.light_gray_color());
        draw_thick_polygon(g, &self.gate_points);
        self.set_voltage_color(g, self.b.volts[2]);
        draw_thick_line(g, self.point3, self.lead3);
        self.update_dot_count(g);
        let cc = self.b.cur_count;
        let (l2, p2) = (self.b.lead2, self.b.point2);
        self.draw_dots(g, l2, p2, cc);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("tri-state buffer".to_string());
        arr.push(if self.open {
            "open".to_string()
        } else {
            "closed".to_string()
        });
        arr.push(format!(
            "Vd = {}",
            get_voltage_d_text(self.get_voltage_diff())
        ));
        arr.push(format!("I = {}", get_current_d_text(self.get_current())));
        arr.push(format!("Vc = {}", get_voltage_text(self.b.volts[2])));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("On Resistance (ohms)", self.r_on))
        } else if n == 1 {
            Some(EditInfo::value("Off Resistance (ohms)", self.r_off))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if n == 0 && *x > 0.0 {
                self.r_on = *x;
            }
            if n == 1 && *x > 0.0 {
                self.r_off = *x;
            }
        }
        false
    }
}
