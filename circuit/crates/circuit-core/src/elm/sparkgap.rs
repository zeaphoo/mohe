//! SparkGapElm, port of SparkGapElm.java.

use super::{calc_arrow, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::get_unit_text;

pub struct SparkGapElm {
    pub b: ElmBase,
    pub resistance: f64,
    pub on_resistance: f64,
    pub off_resistance: f64,
    pub breakdown: f64,
    pub hold_current: f64,
    pub state: bool,
    arrow1: Vec<Pt>,
    arrow2: Vec<Pt>,
}

impl SparkGapElm {
    pub fn new(x: i32, y: i32) -> Self {
        SparkGapElm {
            b: ElmBase::new(x, y, 0, 2),
            resistance: 1e9,
            on_resistance: 1e3,
            off_resistance: 1e9,
            breakdown: 1e3,
            hold_current: 0.001,
            state: false,
            arrow1: Vec::new(),
            arrow2: Vec::new(),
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
        let mut e = SparkGapElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.on_resistance = toks.next_f64().unwrap_or(1e3);
        e.off_resistance = toks.next_f64().unwrap_or(1e9);
        e.breakdown = toks.next_f64().unwrap_or(1e3);
        e.hold_current = toks.next_f64().unwrap_or(0.001);
        e.resistance = e.off_resistance;
        e.set_points();
        e
    }
}

impl CircuitElm for SparkGapElm {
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
        ElmKind::SparkGap
    }
    fn dump_type(&self) -> u32 {
        187
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {}",
            fmt_f64(self.on_resistance),
            fmt_f64(self.off_resistance),
            fmt_f64(self.breakdown),
            fmt_f64(self.hold_current)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let dist = 16.0;
        let alen = 8.0;
        self.b.calc_leads(dist + alen);
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        let q1 = interp_point(p1, p2, (dn - alen) / (2.0 * dn));
        self.arrow1 = calc_arrow(p1, q1, alen, alen);
        let q2 = interp_point(p1, p2, (dn + alen) / (2.0 * dn));
        self.arrow2 = calc_arrow(p2, q2, alen, alen);
    }

    fn calculate_current(&mut self) {
        let vd = self.b.volts[0] - self.b.volts[1];
        self.b.current = vd / self.resistance;
    }

    fn reset(&mut self) {
        let n = self.post_count() + self.internal_node_count();
        for i in 0..self.b.volts.len().min(n) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
        self.state = false;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        if self.get_current().abs() < self.hold_current {
            self.state = false;
        }
        let vd = self.b.volts[0] - self.b.volts[1];
        if vd.abs() > self.breakdown {
            self.state = true;
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.resistance = if self.state {
            self.on_resistance
        } else {
            self.off_resistance
        };
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_resistor(n0, n1, self.resistance);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 8.0);
        self.draw_2_leads(g);
        self.set_voltage_color(g, self.b.volts[0]);
        self.set_power_color(g);
        let a1 = self.arrow1.clone();
        g.g.fill_polygon(&a1);
        self.set_voltage_color(g, self.b.volts[1]);
        self.set_power_color(g);
        let a2 = self.arrow2.clone();
        g.g.fill_polygon(&a2);
        if self.state {
            self.do_dots(g);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("spark gap".to_string());
        self.get_basic_info(arr);
        arr.push(if self.state { "on".to_string() } else { "off".to_string() });
        arr.push(format!("Ron = {}", get_unit_text(self.on_resistance, "\u{03a9}")));
        arr.push(format!("Roff = {}", get_unit_text(self.off_resistance, "\u{03a9}")));
        arr.push(format!("Vbreakdown = {}", get_unit_text(self.breakdown, "V")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("On resistance (ohms)", self.on_resistance)),
            1 => Some(EditInfo::value("Off resistance (ohms)", self.off_resistance)),
            2 => Some(EditInfo::value("Breakdown voltage", self.breakdown)),
            3 => Some(EditInfo::value("Holding current (A)", self.hold_current)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if *x > 0.0 {
                match n {
                    0 => self.on_resistance = *x,
                    1 => self.off_resistance = *x,
                    2 => self.breakdown = *x,
                    3 => self.hold_current = *x,
                    _ => {}
                }
            }
        }
        false
    }
}
