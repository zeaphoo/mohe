//! LampElm, port of LampElm.java.

use super::{draw_thick_circle, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point_off, Pt};
use crate::unitfmt::get_unit_text;

const ROOM_TEMP: f64 = 300.0;
const FILAMENT_LEN: f64 = 24.0;

pub struct LampElm {
    pub b: ElmBase,
    pub resistance: f64,
    pub temp: f64,
    pub nom_pow: f64,
    pub nom_v: f64,
    pub warm_time: f64,
    pub cool_time: f64,
    bulb_lead: [Pt; 2],
    filament: [Pt; 2],
    bulb: Pt,
    bulb_r: i32,
}

impl LampElm {
    pub fn new(x: i32, y: i32) -> Self {
        LampElm {
            b: ElmBase::new(x, y, 0, 2),
            resistance: 100.0,
            temp: ROOM_TEMP,
            nom_pow: 100.0,
            nom_v: 120.0,
            warm_time: 0.4,
            cool_time: 0.4,
            bulb_lead: [Pt::new(0, 0); 2],
            filament: [Pt::new(0, 0); 2],
            bulb: Pt::new(0, 0),
            bulb_r: 20,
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
        let mut e = LampElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.temp = toks.next_f64().unwrap_or(ROOM_TEMP);
        if e.temp.is_nan() {
            e.temp = ROOM_TEMP;
        }
        e.nom_pow = toks.next_f64().unwrap_or(100.0);
        e.nom_v = toks.next_f64().unwrap_or(120.0);
        e.warm_time = toks.next_f64().unwrap_or(0.4);
        e.cool_time = toks.next_f64().unwrap_or(0.4);
        e.set_points();
        e
    }

    fn temp_color(&self) -> Color {
        if self.temp < 1200.0 {
            let x = ((255.0 * (self.temp - 800.0) / 400.0) as i32).clamp(0, 255);
            return Color::new(x as u8, 0, 0);
        }
        if self.temp < 1700.0 {
            let x = ((255.0 * (self.temp - 1200.0) / 500.0) as i32).clamp(0, 255);
            return Color::new(255, x as u8, 0);
        }
        if self.temp < 2400.0 {
            let x = ((255.0 * (self.temp - 1700.0) / 700.0) as i32).clamp(0, 255);
            return Color::new(255, 255, x as u8);
        }
        Color::WHITE
    }
}

impl CircuitElm for LampElm {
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
        ElmKind::Lamp
    }
    fn dump_type(&self) -> u32 {
        181
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {} {}",
            fmt_f64(self.temp),
            fmt_f64(self.nom_pow),
            fmt_f64(self.nom_v),
            fmt_f64(self.warm_time),
            fmt_f64(self.cool_time)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        let n = self.post_count() + self.internal_node_count();
        for i in 0..self.b.volts.len().min(n) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
        self.temp = ROOM_TEMP;
        // make sure resistance is not 0 or NaN or current will be NaN before we
        // have a chance to call start_iteration()
        self.resistance = 100.0;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let llen = 16.0;
        self.b.calc_leads(llen);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        self.bulb_r = 20;
        self.filament[0] = interp_point_off(l1, l2, 0.0, -FILAMENT_LEN);
        self.filament[1] = interp_point_off(l1, l2, 1.0, -FILAMENT_LEN);
        let br = FILAMENT_LEN
            - ((self.bulb_r * self.bulb_r) as f64 - llen * llen).sqrt();
        self.bulb_lead[0] = interp_point_off(l1, l2, 0.0, -br);
        self.bulb_lead[1] = interp_point_off(l1, l2, 1.0, -br);
        self.bulb = interp_point(self.filament[0], self.filament[1], 0.5);
    }

    fn calculate_current(&mut self) {
        self.b.current = (self.b.volts[0] - self.b.volts[1]) / self.resistance;
        if self.resistance == 0.0 {
            self.b.current = 0.0;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
    }

    fn start_iteration(&mut self, cx: &mut Cx) {
        // based on http://www.intusoft.com/nlpdf/nl11.pdf
        let nom_r = self.nom_v * self.nom_v / self.nom_pow;
        // this formula doesn't work for values over 5390
        let tp = if self.temp > 5390.0 { 5390.0 } else { self.temp };
        self.resistance = nom_r
            * (1.26104 - 4.90662 * (17.1839 / tp - 0.00318794).sqrt() - 7.8569 / (tp - 187.56));
        let cap = 1.57e-4 * self.nom_pow;
        let capw = cap * self.warm_time / 0.4;
        let capc = cap * self.cool_time / 0.4;
        self.temp += self.get_power() * cx.time_step / capw;
        let cr = 2600.0 / self.nom_pow;
        self.temp -= cx.time_step * (self.temp - ROOM_TEMP) / (capc * cr);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        cx.stamp_resistor(n0, n1, self.resistance);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        let (v1, v2) = (self.b.volts[0], self.b.volts[1]);
        self.b.set_bbox_w(p1, p2, 4.0);
        let br = self.bulb_r;
        self.b.adjust_bbox(self.bulb.x - br, self.bulb.y - br, self.bulb.x + br, self.bulb.y + br);
        self.draw_2_leads(g);
        self.set_power_color(g);
        g.g.set_color(self.temp_color());
        g.g.fill_oval(self.bulb.x - br, self.bulb.y - br, br * 2, br * 2);
        g.g.set_color(g.white_color());
        draw_thick_circle(g, self.bulb.x, self.bulb.y, br as f64);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let (f0, f1) = (self.filament[0], self.filament[1]);
        self.set_voltage_color(g, v1);
        draw_thick_line(g, l1, f0);
        self.set_voltage_color(g, v2);
        draw_thick_line(g, l2, f1);
        self.set_voltage_color(g, (v1 + v2) * 0.5);
        draw_thick_line(g, f0, f1);
        self.update_dot_count(g);
        if !g.drag_elm_active {
            let cc = self.b.cur_count;
            self.draw_dots(g, p1, l1, cc);
            let mut cc2 = cc + (self.b.dn - 16.0) / 2.0;
            self.draw_dots(g, l1, f0, cc2);
            cc2 += FILAMENT_LEN;
            self.draw_dots(g, f0, f1, cc2);
            cc2 += 16.0;
            self.draw_dots(g, f1, l2, cc2);
            self.draw_dots(g, l2, p2, cc);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("lamp".to_string());
        self.get_basic_info(arr);
        arr.push(format!("R = {}", get_unit_text(self.resistance, "\u{03a9}")));
        arr.push(format!("P = {}", get_unit_text(self.get_power(), "W")));
        arr.push(format!("T = {} K", self.temp as i32));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Nominal Power", self.nom_pow)),
            1 => Some(EditInfo::value("Nominal Voltage", self.nom_v)),
            2 => Some(EditInfo::value("Warmup Time (s)", self.warm_time)),
            3 => Some(EditInfo::value("Cooldown Time (s)", self.cool_time)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.nom_pow = *x;
                }
            }
            (1, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.nom_v = *x;
                }
            }
            (2, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.warm_time = *x;
                }
            }
            (3, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.cool_time = *x;
                }
            }
            _ => {}
        }
        false
    }
}
