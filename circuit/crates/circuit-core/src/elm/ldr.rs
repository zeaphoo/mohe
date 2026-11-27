//! LDRElm, port of LDRElm.java (photoresistor).

use super::base::{draw_resistor_box, draw_zigzag};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point_off};
use crate::unitfmt::get_short_unit_text;

pub struct LDRElm {
    pub b: ElmBase,
    // slider position 0.0001 to ~1
    pub position: f64,
    pub resistance: f64,
    pub min_lux: f64,
    pub max_lux: f64,
    pub lux: f64,
    pub slider_text: String,
}

impl LDRElm {
    fn calc_resistance(&self, lux: f64) -> f64 {
        ((self.max_lux - lux + 1.0) * 10.0).round()
    }

    fn lux_from_slider_pos(&self) -> f64 {
        self.max_lux * self.position + self.min_lux
    }

    fn update_from_position(&mut self) {
        self.lux = self.lux_from_slider_pos();
        self.resistance = self.calc_resistance(self.lux);
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut e = LDRElm {
            b: ElmBase::new(x, y, 0, 2),
            position: 0.34,
            resistance: 0.0,
            min_lux: 0.1,    // dark
            max_lux: 10000.0, // sunlight
            lux: 0.0,
            slider_text: "Light Brightness".to_string(),
        };
        e.update_from_position();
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
        let mut e = LDRElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.position = toks.next_f64().unwrap_or(0.34);
        e.update_from_position();
        if let Some(t) = toks.next_str() {
            e.slider_text = crate::dump::unescape(t);
        }
        e.set_points();
        e
    }
}

impl CircuitElm for LDRElm {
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
        ElmKind::Ldr
    }
    fn dump_type(&self) -> u32 {
        374
    }
    fn dump_extra(&self) -> String {
        use crate::dump::{escape, fmt_f64};
        format!("{} {}", fmt_f64(self.position), escape(&self.slider_text))
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
        // Java slider quantizes position to 101 values (offset .0001)
        self.position = (self.position * 100.0) as i32 as f64 * 0.0099 + 0.0001;
        self.update_from_position();
    }

    fn calculate_current(&mut self) {
        self.b.current = (self.b.volts[0] - self.b.volts[1]) / self.resistance;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.update_from_position();
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_resistor(n0, n1, self.resistance);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 6.0;
        let (v1, v2) = (self.b.volts[0], self.b.volts[1]);
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        self.draw_2_leads(g);
        self.set_power_color(g);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let grad = g.show_volts;
        let c1 = self.get_voltage_color(g, v1);
        let c2 = self.get_voltage_color(g, v2);
        if g.euro_resistor {
            draw_resistor_box(g, l1, l2, hs, grad, c1, c2);
        } else {
            draw_zigzag(g, l1, l2, hs, grad, c1, c2);
        }
        // two arrows shining on the body (local coords from Java transform)
        let len = distance(l1, l2);
        if len > 0.0 {
            g.g.set_line_width(3.0);
            let mut seg = |x0: f64, y0: f64, x1: f64, y1: f64| {
                let a = interp_point_off(l1, l2, x0 / len, -y0);
                let b = interp_point_off(l1, l2, x1 / len, -y1);
                g.g.line(a.x, a.y, b.x, b.y);
            };
            // arrow 1
            seg(-8.0, 26.0, 8.0, 12.0);
            seg(2.0, 12.0, 8.0, 12.0);
            seg(8.0, 12.0, 8.0, 18.0);
            // arrow 2
            seg(12.0, 26.0, 26.0, 12.0);
            seg(20.0, 12.0, 26.0, 12.0);
            seg(26.0, 12.0, 26.0, 18.0);
            g.g.set_line_width(1.0);
        }
        if g.show_values {
            let s = get_short_unit_text(self.resistance, "\u{03a9}");
            self.draw_values(g, &s, hs);
        }
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("photoresistor".to_string());
        self.get_basic_info(arr);
        arr.push(format!(
            "R = {}",
            crate::unitfmt::get_unit_text(self.resistance, "\u{03a9}")
        ));
        arr.push(format!(
            "P = {}",
            crate::unitfmt::get_unit_text(self.get_power(), "W")
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::text("Slider Text", self.slider_text.clone()))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Text(t) = v {
                self.slider_text = t.clone();
            }
        }
        self.update_from_position();
        false
    }
}
