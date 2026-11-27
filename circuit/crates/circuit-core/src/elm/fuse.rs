//! FuseElm, port of FuseElm.java.

use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::interp_point_off;
use crate::unitfmt::get_unit_text;

const BLOWN_RESISTANCE: f64 = 1e9;

pub struct FuseElm {
    pub b: ElmBase,
    pub resistance: f64,
    pub heat: f64,
    pub i2t: f64,
    pub blown: bool,
}

impl FuseElm {
    pub fn new(x: i32, y: i32) -> Self {
        FuseElm {
            b: ElmBase::new(x, y, 0, 2),
            // from littelfuse 218 datasheet
            resistance: 0.0613,
            i2t: 6.73,
            heat: 0.0,
            blown: false,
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
        let mut e = FuseElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.resistance = toks.next_f64().unwrap_or(0.0613);
        e.i2t = toks.next_f64().unwrap_or(6.73);
        e.heat = toks.next_f64().unwrap_or(0.0);
        e.blown = toks.next_str() == Some("true");
        e.set_points();
        e
    }

    fn temp_color(&self, g: &DrawCtx) -> Color {
        let c = self.get_voltage_color(g, self.b.volts[0]);
        let temp = self.heat / self.i2t;
        if temp < 1.0 / 3.0 {
            let val = temp * 3.0;
            let x = ((255.0 * val) as i32).clamp(0, 255);
            return Color::new(
                (x + (255 - x) * c.r as i32 / 255) as u8,
                ((255 - x) * c.g as i32 / 255) as u8,
                ((255 - x) * c.b as i32 / 255) as u8,
            );
        }
        if temp < 2.0 / 3.0 {
            let x = (((temp - 1.0 / 3.0) * 3.0 * 255.0) as i32).clamp(0, 255);
            return Color::new(255, x as u8, 0);
        }
        if temp < 1.0 {
            let x = (((temp - 0.6666) * 3.0 * 255.0) as i32).clamp(0, 255);
            return Color::new(255, 255, x as u8);
        }
        Color::WHITE
    }
}

impl CircuitElm for FuseElm {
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
        ElmKind::Fuse
    }
    fn dump_type(&self) -> u32 {
        404
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {}",
            fmt_f64(self.resistance),
            fmt_f64(self.i2t),
            fmt_f64(self.heat),
            self.blown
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
        self.heat = 0.0;
        self.blown = false;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(16.0);
    }

    fn calculate_current(&mut self) {
        let r = if self.blown { BLOWN_RESISTANCE } else { self.resistance };
        self.b.current = (self.b.volts[0] - self.b.volts[1]) / r;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
    }

    fn start_iteration(&mut self, cx: &mut Cx) {
        let i = self.get_current();
        // accumulate heat
        self.heat += i * i * cx.time_step;
        // dissipate heat. we assume the fuse can dissipate its entire i2t in 3 seconds
        self.heat -= cx.time_step * self.i2t / 3.0;
        if self.heat < 0.0 {
            self.heat = 0.0;
        }
        if self.heat > self.i2t {
            self.blown = true;
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        let r = if self.blown { BLOWN_RESISTANCE } else { self.resistance };
        cx.stamp_resistor(n0, n1, r);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let segments = 16;
        let hs = 6.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        self.draw_2_leads(g);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let len = crate::geom::distance(l1, l2);
        if len > 0.0 && !self.blown {
            g.g.set_line_width(3.0);
            g.g.set_color(self.temp_color(g));
            let mut prev = l1;
            for i in 1..=segments {
                let pt = interp_point_off(
                    l1,
                    l2,
                    i as f64 / segments as f64,
                    -hs * (i as f64 * std::f64::consts::PI * 2.0 / segments as f64).sin(),
                );
                g.g.line(prev.x, prev.y, pt.x, pt.y);
                prev = pt;
            }
            g.g.set_line_width(1.0);
        }
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(if self.blown {
            "fuse (blown)".to_string()
        } else {
            "fuse".to_string()
        });
        self.get_basic_info(arr);
        arr.push(format!("R = {}", get_unit_text(self.resistance, "\u{03a9}")));
        arr.push(format!("I2t = {}", self.i2t));
        if !self.blown {
            arr.push(format!("{}% melted", (self.heat * 100.0 / self.i2t) as i32));
        }
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("I2t", self.i2t)),
            1 => Some(EditInfo::value("Resistance", self.resistance)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.i2t = *x;
                }
            }
            (1, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.resistance = *x;
                }
            }
            _ => {}
        }
        false
    }
}
