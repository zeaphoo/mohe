//! FMElm, port of FMElm.java (dump type 201).

use std::any::Any;
use std::f64::consts::PI;

use super::{
    draw_thick_circle, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm,
};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::fmt_f64;
use crate::geom::interp_point;
use crate::unitfmt::{get_current_text, get_unit_text, get_voltage_text};

const FLAG_COS: u32 = 2;
const CIRCLE_SIZE: i32 = 17;

pub struct FMElm {
    pub b: ElmBase,
    pub carrierfreq: f64,
    pub signalfreq: f64,
    pub max_voltage: f64,
    pub freq_time_zero: f64,
    pub deviation: f64,
    pub lasttime: f64,
    pub funcx: f64,
}

impl FMElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = FMElm {
            b: ElmBase::new(x, y, 0, 1),
            carrierfreq: 800.0,
            signalfreq: 40.0,
            max_voltage: 5.0,
            freq_time_zero: 0.0,
            deviation: 200.0,
            lasttime: 0.0,
            funcx: 0.0,
        };
        e.reset();
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        mut f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let carrierfreq = toks.next_f64().unwrap_or(800.0);
        let signalfreq = toks.next_f64().unwrap_or(40.0);
        let max_voltage = toks.next_f64().unwrap_or(5.0);
        let deviation = toks.next_f64().unwrap_or(200.0);
        if f & FLAG_COS != 0 {
            f &= !FLAG_COS;
        }
        let mut e = FMElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            carrierfreq,
            signalfreq,
            max_voltage,
            freq_time_zero: 0.0,
            deviation,
            lasttime: 0.0,
            funcx: 0.0,
        };
        e.reset();
        e
    }

    // Java getVoltage (mutates lasttime/funcx)
    pub fn get_voltage_at(&mut self, t: f64) -> f64 {
        let delta_t = t - self.lasttime;
        self.lasttime = t;
        let signalamplitude = (2.0 * PI * (t - self.freq_time_zero) * self.signalfreq).sin();
        self.funcx += delta_t * (self.carrierfreq + signalamplitude * self.deviation);
        (2.0 * PI * self.funcx).sin() * self.max_voltage
    }
}

impl CircuitElm for FMElm {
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
        ElmKind::Fm
    }
    fn dump_type(&self) -> u32 {
        201
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {}",
            fmt_f64(self.carrierfreq),
            fmt_f64(self.signalfreq),
            fmt_f64(self.max_voltage),
            fmt_f64(self.deviation)
        )
    }

    fn post_count(&self) -> usize {
        1
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        true
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }
    fn get_power(&self) -> f64 {
        -self.get_voltage_diff() * self.b.current
    }

    // Java reset only clears freqTimeZero/curcount (not lasttime/funcx)
    fn reset(&mut self) {
        self.freq_time_zero = 0.0;
        self.b.cur_count = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_voltage_source_var(0, self.b.nodes[0], self.b.volt_source);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        let v = self.get_voltage_at(cx.t);
        cx.update_voltage_source(0, self.b.nodes[0], self.b.volt_source, v);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        if dn > 0.0 {
            self.b.lead1 = interp_point(p1, p2, 1.0 - CIRCLE_SIZE as f64 / dn);
        }
    }

    // Java draw also calls getVoltage() (result unused); that call runs at
    // sim.t right after doStep so deltaT == 0 and state is unchanged — skipped
    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, CIRCLE_SIZE as f64);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        let l1 = self.b.lead1;
        draw_thick_line(g, p1, l1);

        let sz = 12.0;
        g.g
            .set_color(if self.needs_highlight() { Color::CYAN } else { g.white_color() });
        self.set_power_color(g);
        let (x2, y2) = (self.b.x2, self.b.y2);
        let s = "FM";
        let w = g.g.text_width(s, sz);
        self.b.adjust_bbox(
            x2 - (w as i32) / 2,
            y2 - (sz / 2.0) as i32,
            x2 + (w as i32) / 2,
            y2 + (sz / 2.0) as i32,
        );
        g.g.text(s, x2 as f64 - w / 2.0, y2 as f64 + sz * 0.35, sz);

        g.g
            .set_color(if self.needs_highlight() { Color::CYAN } else { Color::GRAY });
        self.set_power_color(g);
        draw_thick_circle(g, x2, y2, CIRCLE_SIZE as f64);
        self.b.adjust_bbox(
            x2 - CIRCLE_SIZE,
            y2 - CIRCLE_SIZE,
            x2 + CIRCLE_SIZE,
            y2 + CIRCLE_SIZE,
        );

        self.draw_posts(g);
        let (cur, cc) = (self.b.current, self.b.cur_count);
        self.b.cur_count = self.update_dot_count_cur(g, -cur, cc);
        if !g.drag_elm_active {
            let cc = self.b.cur_count;
            self.draw_dots(g, p1, l1, cc);
        }
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("FM Source".to_string());
        arr.push(format!("I = {}", get_current_text(self.get_current())));
        arr.push(format!("V = {}", get_voltage_text(self.get_voltage_diff())));
        arr.push(format!("cf = {}", get_unit_text(self.carrierfreq, "Hz")));
        arr.push(format!("sf = {}", get_unit_text(self.signalfreq, "Hz")));
        arr.push(format!("dev = {}", get_unit_text(self.deviation, "Hz")));
        arr.push(format!("Vmax = {}", get_voltage_text(self.max_voltage)));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Max Voltage", self.max_voltage)),
            1 => Some(EditInfo::value("Carrier Frequency (Hz)", self.carrierfreq)),
            2 => Some(EditInfo::value("Signal Frequency (Hz)", self.signalfreq)),
            3 => Some(EditInfo::value("Deviation (Hz)", self.deviation)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            match n {
                0 => self.max_voltage = *x,
                1 => self.carrierfreq = *x,
                2 => self.signalfreq = *x,
                3 => self.deviation = *x,
                _ => {}
            }
        }
        false
    }
}
