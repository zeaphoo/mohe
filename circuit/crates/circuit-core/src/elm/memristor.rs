//! MemristorElm, port of MemristorElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::interp_point_off;
use crate::unitfmt::get_unit_text;

pub struct MemristorElm {
    pub b: ElmBase,
    pub r_on: f64,
    pub r_off: f64,
    pub dope_width: f64,
    pub total_width: f64,
    pub mobility: f64,
    pub resistance: f64,
}

impl MemristorElm {
    pub fn new(x: i32, y: i32) -> Self {
        MemristorElm {
            b: ElmBase::new(x, y, 0, 2),
            r_on: 100.0,
            r_off: 160.0 * 100.0,
            dope_width: 0.0,
            total_width: 10e-9, // meters
            mobility: 1e-10,     // m^2/sV
            resistance: 100.0,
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
        let mut e = MemristorElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.r_on = toks.next_f64().unwrap_or(100.0);
        e.r_off = toks.next_f64().unwrap_or(160.0 * e.r_on);
        e.dope_width = toks.next_f64().unwrap_or(0.0);
        e.total_width = toks.next_f64().unwrap_or(10e-9);
        e.mobility = toks.next_f64().unwrap_or(1e-10);
        if let Some(c) = toks.next_f64() {
            e.b.current = c;
        }
        e.resistance = 100.0;
        e.set_points();
        e
    }
}

impl CircuitElm for MemristorElm {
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
        ElmKind::Memristor
    }
    fn dump_type(&self) -> u32 {
        b'm' as u32
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {} {} {}",
            fmt_f64(self.r_on),
            fmt_f64(self.r_off),
            fmt_f64(self.dope_width),
            fmt_f64(self.total_width),
            fmt_f64(self.mobility),
            fmt_f64(self.b.current)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
    }

    fn calculate_current(&mut self) {
        self.b.current = (self.b.volts[0] - self.b.volts[1]) / self.resistance;
    }

    fn reset(&mut self) {
        let n = self.post_count() + self.internal_node_count();
        for i in 0..self.b.volts.len().min(n) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
        self.dope_width = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
    }

    fn start_iteration(&mut self, cx: &mut Cx) {
        let wd = self.dope_width / self.total_width;
        self.dope_width += cx.time_step * self.mobility * self.r_on * self.b.current
            / self.total_width;
        if self.dope_width < 0.0 {
            self.dope_width = 0.0;
        }
        if self.dope_width > self.total_width {
            self.dope_width = self.total_width;
        }
        self.resistance = self.r_on * wd + self.r_off * (1.0 - wd);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_resistor(n0, n1, self.resistance);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let segments = 6;
        let (v1, v2) = (self.b.volts[0], self.b.volts[1]);
        let hs = 2.0 + 8.0 * (1.0 - self.dope_width / self.total_width);
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        self.draw_2_leads(g);
        self.set_power_color(g);
        let segf = 1.0 / segments as f64;
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        // draw square-wave style zigzag
        let mut ox = 0i32;
        for i in 0..=segments {
            let mut nx = if (i & 1) == 0 { 1 } else { -1 };
            if i == segments {
                nx = 0;
            }
            let v = v1 + (v2 - v1) * i as f64 / segments as f64;
            self.set_voltage_color(g, v);
            let ps1 = interp_point_off(l1, l2, i as f64 * segf, -hs * ox as f64);
            let ps2 = interp_point_off(l1, l2, i as f64 * segf, -hs * nx as f64);
            draw_thick_line(g, ps1, ps2);
            if i == segments {
                break;
            }
            let ps1 = interp_point_off(l1, l2, (i + 1) as f64 * segf, -hs * nx as f64);
            draw_thick_line(g, ps1, ps2);
            ox = nx;
        }
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("memristor".to_string());
        self.get_basic_info(arr);
        arr.push(format!("R = {}", get_unit_text(self.resistance, "\u{03a9}")));
        arr.push(format!("P = {}", get_unit_text(self.get_power(), "W")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Min Resistance (ohms)", self.r_on)),
            1 => Some(EditInfo::value("Max Resistance (ohms)", self.r_off)),
            2 => Some(EditInfo::value(
                "Width of Doped Region (nm)",
                self.dope_width * 1e9,
            )),
            3 => Some(EditInfo::value("Total Width (nm)", self.total_width * 1e9)),
            4 => Some(EditInfo::value(
                "Mobility (um^2/(s*V))",
                self.mobility * 1e12,
            )),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            match n {
                0 => self.r_on = *x,
                1 => self.r_off = *x,
                2 => self.dope_width = *x * 1e-9,
                3 => self.total_width = *x * 1e-9,
                4 => self.mobility = *x * 1e-12,
                _ => {}
            }
        }
        false
    }
}
