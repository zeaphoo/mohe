//! ThermistorNTCElm, port of ThermistorNTCElm.java.
//! NTC thermistor model after http://www.giangrandi.ch/electronics/ntc/ntc.shtml

use super::base::{draw_resistor_box, draw_zigzag};
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point_off};
use crate::unitfmt::{get_short_unit_text, get_unit_text};

const T0: f64 = 273.15;
const T25: f64 = T0 + 25.0;

pub struct ThermistorNTCElm {
    pub b: ElmBase,
    // slider position 0.005 to 0.995
    pub position: f64,
    pub resistance: f64,
    pub min_tempr: f64, // Celsius
    pub max_tempr: f64,
    pub temperature: f64,
    pub r25: f64,
    pub r50: f64,
    pub b25100: f64,
    pub slider_text: String,
}

impl ThermistorNTCElm {
    // determine constant B25100 from two R values at two temperatures
    fn calc_b25100(r25: f64, r50: f64) -> f64 {
        let kelvin1 = T0 + 25.0;
        let kelvin2 = T0 + 50.0;
        (r25.ln() - r50.ln()) / (1.0 / kelvin1 - 1.0 / kelvin2)
    }

    fn calc_resistance(&self, tempr: f64) -> f64 {
        (self.r25 * (self.b25100 * (1.0 / (tempr + T0) - 1.0 / T25)).exp()).round()
    }

    fn tempr_from_slider_pos(&self) -> f64 {
        (self.position * (self.max_tempr - self.min_tempr) + self.min_tempr).round()
    }

    fn update_from_position(&mut self) {
        self.temperature = self.tempr_from_slider_pos();
        self.resistance = self.calc_resistance(self.temperature);
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut e = ThermistorNTCElm {
            b: ElmBase::new(x, y, 0, 2),
            position: 0.34, // 25 degC for -40 to 150 degC
            resistance: 0.0,
            min_tempr: -40.0,
            max_tempr: 150.0,
            temperature: 0.0,
            r25: 10000.0, // default 10k thermistor e.g. NTCLE100E3010 Vishay
            r50: 3605.0,
            b25100: 0.0,
            slider_text: "Temperature".to_string(),
        };
        e.b25100 = ThermistorNTCElm::calc_b25100(e.r25, e.r50);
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
        let mut e = ThermistorNTCElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.r25 = toks.next_f64().unwrap_or(10000.0);
        e.r50 = toks.next_f64().unwrap_or(3605.0);
        e.min_tempr = toks.next_f64().unwrap_or(-40.0);
        e.max_tempr = toks.next_f64().unwrap_or(150.0);
        e.position = toks.next_f64().unwrap_or(0.34);
        e.b25100 = ThermistorNTCElm::calc_b25100(e.r25, e.r50);
        e.update_from_position();
        if let Some(t) = toks.next_str() {
            e.slider_text = crate::dump::unescape(t);
        }
        e.set_points();
        e
    }
}

impl CircuitElm for ThermistorNTCElm {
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
        ElmKind::Thermistor
    }
    fn dump_type(&self) -> u32 {
        350
    }
    fn dump_extra(&self) -> String {
        use crate::dump::{escape, fmt_f64};
        format!(
            "{} {} {} {} {} {}",
            fmt_f64(self.r25),
            fmt_f64(self.r50),
            fmt_f64(self.min_tempr),
            fmt_f64(self.max_tempr),
            fmt_f64(self.position),
            escape(&self.slider_text)
        )
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
        // Java slider quantizes position to 101 values
        self.position = (self.position * 100.0) as i32 as f64 * 0.0099 + 0.005;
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
        // thermistor symbol: horizontal tail then diagonal through the body
        let len = distance(l1, l2);
        if len > 0.0 {
            let pa = interp_point_off(l1, l2, -hs / len, 2.0 * hs);
            let pb = interp_point_off(l1, l2, hs / len, 2.0 * hs);
            let pc = interp_point_off(l1, l2, 1.0, -2.0 * hs);
            draw_thick_line(g, pa, pb);
            draw_thick_line(g, pb, pc);
        }
        if g.show_values {
            let s = get_short_unit_text(self.resistance, "");
            let t = format!("{}\u{00b0}C={} \u{03a9}", self.temperature as i32, s);
            self.draw_values(g, &t, hs);
        }
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("thermistor".to_string());
        self.get_basic_info(arr);
        arr.push(format!("R = {}", get_unit_text(self.resistance, "\u{03a9}")));
        arr.push(format!("P = {}", get_unit_text(self.get_power(), "W")));
        arr.push(format!("T = {}", get_unit_text(self.temperature, "\u{00b0}C")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("R at 25\u{00b0}C", self.r25)),
            1 => Some(EditInfo::value("R at 50\u{00b0}C", self.r50)),
            2 => Some(EditInfo::value("Slider min temp (\u{00b0}C)", self.min_tempr)),
            3 => Some(EditInfo::value("Slider max temp (\u{00b0}C)", self.max_tempr)),
            4 => Some(EditInfo::text("Slider Text", self.slider_text.clone())),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.r25 = *x;
                }
            }
            1 => {
                if let EditValue::Num(x) = v {
                    self.r50 = *x;
                }
            }
            2 => {
                if let EditValue::Num(x) = v {
                    self.min_tempr = *x;
                }
            }
            3 => {
                if let EditValue::Num(x) = v {
                    self.max_tempr = *x;
                }
            }
            4 => {
                if let EditValue::Text(t) = v {
                    self.slider_text = t.clone();
                }
            }
            _ => return false,
        }
        self.b25100 = ThermistorNTCElm::calc_b25100(self.r25, self.r50);
        self.update_from_position();
        false
    }
}
