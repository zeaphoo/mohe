//! ResistorElm, port of ResistorElm.java.

use super::base::{draw_resistor_box, draw_zigzag};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::unitfmt::{get_short_unit_text, get_unit_text};

pub struct ResistorElm {
    pub b: ElmBase,
    pub resistance: f64,
}

impl ResistorElm {
    pub fn new(x: i32, y: i32) -> Self {
        ResistorElm {
            b: ElmBase::new(x, y, 0, 2),
            resistance: 1000.0,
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
        let resistance = toks.next_f64().unwrap_or(1000.0);
        ResistorElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            resistance,
        }
    }
    pub fn set_resistance(&mut self, r: f64) {
        self.resistance = r;
    }
}

impl CircuitElm for ResistorElm {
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
        ElmKind::Resistor
    }
    fn dump_type(&self) -> u32 {
        b'r' as u32
    }
    fn dump_extra(&self) -> String {
        crate::dump::fmt_f64(self.resistance)
    }
    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
    }
    fn calculate_current(&mut self) {
        self.b.current = (self.b.volts[0] - self.b.volts[1]) / self.resistance;
    }
    fn stamp(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_resistor(n0, n1, self.resistance);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 6.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let (v1, v2) = (self.b.volts[0], self.b.volts[1]);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        self.b.set_bbox_w(p1, p2, hs);
        self.draw_2_leads(g);
        let grad = g.show_volts;
        let c1 = self.get_voltage_color(g, v1);
        let c2 = self.get_voltage_color(g, v2);
        if !grad {
            // Java: color left over from draw2Leads unless power view overrides
            let c = self.get_voltage_color(g, v2);
            g.g.set_color(c);
            self.set_power_color(g);
        }
        if g.euro_resistor {
            draw_resistor_box(g, l1, l2, hs, grad, c1, c2);
        } else {
            draw_zigzag(g, l1, l2, hs, grad, c1, c2);
        }
        if g.show_values {
            let s = get_short_unit_text(self.resistance, "");
            self.draw_values(g, &s, hs + 2.0);
        }
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("resistor".to_string());
        self.get_basic_info(arr);
        arr.push(format!("R = {}", get_unit_text(self.resistance, "\u{03a9}")));
        arr.push(format!("P = {}", get_unit_text(self.get_power(), "W")));
    }
    fn get_scope_text(&self) -> String {
        format!("resistor, {}", get_unit_text(self.resistance, "\u{03a9}"))
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("Resistance (ohms)", self.resistance))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(val) = v {
                if *val > 0.0 {
                    self.resistance = *val;
                }
            }
        }
        false
    }
}
