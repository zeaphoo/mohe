//! RailElm (single-terminal voltage source), port of RailElm.java.
//! Standalone reimplementation of the VoltageElm behavior for a 1-post
//! source whose other terminal is implicit ground.

use super::voltage::{
    DEFAULT_PULSE_DUTY, WF_AC, WF_DC, WF_NOISE, WF_PULSE, WF_SAWTOOTH, WF_SQUARE, WF_TRIANGLE,
    WF_VAR,
};
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::{
    format as fmt_num, get_current_text, get_short_unit_text, get_unit_text, get_voltage_text,
};

const FLAG_COS: u32 = 2;
const FLAG_PULSE_DUTY: u32 = 4;

pub const FLAG_CLOCK: u32 = 1;
pub const CIRCLE_SIZE: i32 = 17;

pub struct RailElm {
    pub b: ElmBase,
    pub waveform: i32,
    pub frequency: f64,
    pub max_voltage: f64,
    pub freq_time_zero: f64,
    pub bias: f64,
    pub phase_shift: f64,
    pub duty_cycle: f64,
    pub noise_value: f64,
    noise_seed: u64,
}

impl RailElm {
    pub fn new(x: i32, y: i32) -> Self {
        Self::new_wf(x, y, WF_DC)
    }

    pub fn new_wf(x: i32, y: i32, wf: i32) -> Self {
        RailElm {
            b: ElmBase::new(x, y, 0, 1),
            waveform: wf,
            frequency: 40.0,
            max_voltage: 5.0,
            freq_time_zero: 0.0,
            bias: 0.0,
            phase_shift: 0.0,
            duty_cycle: 0.5,
            noise_value: 0.0,
            noise_seed: 0x9e3779b97f4a7c15,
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
        Self::from_dump_base(x, y, x2, y2, f, toks)
    }

    // shared undump for RailElm and its subclasses (VoltageElm tokens)
    pub fn from_dump_base(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        mut f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let waveform = toks.next_i32().unwrap_or(WF_DC);
        let frequency = toks.next_f64().unwrap_or(40.0);
        let max_voltage = toks.next_f64().unwrap_or(5.0);
        let bias = toks.next_f64().unwrap_or(0.0);
        let mut phase_shift = toks.next_f64().unwrap_or(0.0);
        let mut duty_cycle = toks.next_f64().unwrap_or(0.5);
        if f & FLAG_COS != 0 {
            f &= !FLAG_COS;
            phase_shift = std::f64::consts::PI / 2.0;
        }
        // old circuit files have the wrong duty cycle for pulse waveforms
        if f & FLAG_PULSE_DUTY == 0 && waveform == WF_PULSE {
            duty_cycle = DEFAULT_PULSE_DUTY;
        }
        let mut e = RailElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            waveform,
            frequency,
            max_voltage,
            freq_time_zero: 0.0,
            bias,
            phase_shift,
            duty_cycle,
            noise_value: 0.0,
            noise_seed: 0x9e3779b97f4a7c15,
        };
        e.reset_rail();
        e
    }

    pub fn dump_extra_rail(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {} {} {}",
            self.waveform,
            fmt_f64(self.frequency),
            fmt_f64(self.max_voltage),
            fmt_f64(self.bias),
            fmt_f64(self.phase_shift),
            fmt_f64(self.duty_cycle)
        )
    }

    fn triangle_func(x: f64) -> f64 {
        let pi = std::f64::consts::PI;
        if x < pi {
            x * (2.0 / pi) - 1.0
        } else {
            1.0 - (x - pi) * (2.0 / pi)
        }
    }

    pub fn get_voltage(&self, cx: &Cx) -> f64 {
        let pi = std::f64::consts::PI;
        if self.waveform != WF_DC && cx.dc_analysis {
            return self.bias;
        }
        let w = 2.0 * pi * (cx.t - self.freq_time_zero) * self.frequency + self.phase_shift;
        let wmod = ((w % (2.0 * pi)) + 2.0 * pi) % (2.0 * pi);
        match self.waveform {
            WF_DC => self.max_voltage + self.bias,
            WF_AC => w.sin() * self.max_voltage + self.bias,
            WF_SQUARE => {
                self.bias
                    + if wmod > 2.0 * pi * self.duty_cycle {
                        -self.max_voltage
                    } else {
                        self.max_voltage
                    }
            }
            WF_TRIANGLE => self.bias + Self::triangle_func(wmod) * self.max_voltage,
            WF_SAWTOOTH => self.bias + wmod * (self.max_voltage / pi) - self.max_voltage,
            WF_PULSE => {
                if wmod < 2.0 * pi * self.duty_cycle {
                    self.max_voltage + self.bias
                } else {
                    self.bias
                }
            }
            WF_NOISE => self.noise_value,
            _ => 0.0,
        }
    }

    // voltage shown by the draw code for WF_DC/WF_VAR rails (no Cx available
    // at draw time); WF_VAR rails keep `frequency` holding the current value
    pub fn text_voltage(&self) -> f64 {
        if self.waveform == WF_VAR {
            self.frequency
        } else {
            self.max_voltage + self.bias
        }
    }

    // Java uses sim.random; deterministic xorshift64* substitute (see voltage.rs)
    fn next_noise(&mut self) -> f64 {
        let mut x = self.noise_seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.noise_seed = x;
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    }

    pub fn step_noise(&mut self) {
        if self.waveform == WF_NOISE {
            let u = self.next_noise();
            self.noise_value = (u * 2.0 - 1.0) * self.max_voltage + self.bias;
        }
    }

    pub fn reset_rail(&mut self) {
        self.freq_time_zero = 0.0;
        self.b.cur_count = 0.0;
    }

    pub fn set_points_rail(&mut self) {
        self.b.set_points_inner();
        let len = if self.waveform == WF_DC || self.waveform == WF_VAR {
            8.0
        } else {
            (CIRCLE_SIZE * 2) as f64
        };
        self.b.calc_leads(len);
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        if dn > 0.0 {
            self.b.lead1 = interp_point(p1, p2, 1.0 - CIRCLE_SIZE as f64 / dn);
        }
    }

    pub fn stamp_rail(&mut self, cx: &mut Cx) {
        let (n0, vs) = (self.b.nodes[0], self.b.volt_source);
        if self.waveform == WF_DC {
            let v = self.get_voltage(cx);
            cx.stamp_voltage_source(0, n0, vs, v);
        } else {
            cx.stamp_voltage_source_var(0, n0, vs);
        }
    }

    pub fn do_step_rail(&mut self, cx: &mut Cx) {
        if self.waveform != WF_DC {
            let v = self.get_voltage(cx);
            let (n0, vs) = (self.b.nodes[0], self.b.volt_source);
            cx.update_voltage_source(0, n0, vs, v);
        }
    }

    // Java drawRailText: centered text at x2,y2 in white/cyan with power color
    pub fn draw_rail_text(&mut self, g: &mut DrawCtx, s: &str) {
        g.g
            .set_color(if self.needs_highlight() { Color::CYAN } else { g.white_color() });
        self.set_power_color(g);
        let sz = g.font_size;
        let w = g.g.text_width(s, sz);
        let (x2, y2) = (self.b.x2, self.b.y2);
        let h2 = (sz / 2.0) as i32;
        self.b
            .adjust_bbox(x2 - (w as i32) / 2, y2 - h2, x2 + (w as i32) / 2, y2 + h2);
        g.g.text(s, x2 as f64 - w / 2.0, y2 as f64 + sz * 0.35, sz);
    }

    // Java drawWaveform(g, point2)
    pub fn draw_waveform_rail(&mut self, g: &mut DrawCtx) {
        let (xc, yc) = (self.b.x2, self.b.y2);
        g.g
            .set_color(if self.needs_highlight() { Color::CYAN } else { Color::GRAY });
        self.set_power_color(g);
        if self.waveform != WF_NOISE {
            g.g.set_line_width(3.0);
            g.g.stroke_circle(xc, yc, CIRCLE_SIZE as f64);
            g.g.set_line_width(1.0);
        }
        let wl = 8;
        self.b.adjust_bbox(
            xc - CIRCLE_SIZE,
            yc - CIRCLE_SIZE,
            xc + CIRCLE_SIZE,
            yc + CIRCLE_SIZE,
        );
        match self.waveform {
            WF_SQUARE => {
                let mut xc2 = (wl as f64 * 2.0 * self.duty_cycle - wl as f64) as i32 + xc;
                xc2 = xc2.max(xc - wl + 3).min(xc + wl - 3);
                draw_thick_line(g, Pt::new(xc - wl, yc - wl), Pt::new(xc - wl, yc));
                draw_thick_line(g, Pt::new(xc - wl, yc - wl), Pt::new(xc2, yc - wl));
                draw_thick_line(g, Pt::new(xc2, yc - wl), Pt::new(xc2, yc + wl));
                draw_thick_line(g, Pt::new(xc + wl, yc + wl), Pt::new(xc2, yc + wl));
                draw_thick_line(g, Pt::new(xc + wl, yc), Pt::new(xc + wl, yc + wl));
            }
            WF_PULSE => {
                let yc = yc + wl / 2;
                draw_thick_line(g, Pt::new(xc - wl, yc - wl), Pt::new(xc - wl, yc));
                draw_thick_line(g, Pt::new(xc - wl, yc - wl), Pt::new(xc - wl / 2, yc - wl));
                draw_thick_line(g, Pt::new(xc - wl / 2, yc - wl), Pt::new(xc - wl / 2, yc));
                draw_thick_line(g, Pt::new(xc - wl / 2, yc), Pt::new(xc + wl, yc));
            }
            WF_SAWTOOTH => {
                draw_thick_line(g, Pt::new(xc, yc - wl), Pt::new(xc - wl, yc));
                draw_thick_line(g, Pt::new(xc, yc - wl), Pt::new(xc, yc + wl));
                draw_thick_line(g, Pt::new(xc, yc + wl), Pt::new(xc + wl, yc));
            }
            WF_TRIANGLE => {
                let xl = 5;
                draw_thick_line(g, Pt::new(xc - xl * 2, yc), Pt::new(xc - xl, yc - wl));
                draw_thick_line(g, Pt::new(xc - xl, yc - wl), Pt::new(xc, yc));
                draw_thick_line(g, Pt::new(xc, yc), Pt::new(xc + xl, yc + wl));
                draw_thick_line(g, Pt::new(xc + xl, yc + wl), Pt::new(xc + xl * 2, yc));
            }
            WF_NOISE => {
                g.g.set_color(if self.needs_highlight() {
                    Color::CYAN
                } else {
                    g.white_color()
                });
                self.set_power_color(g);
                let w = g.g.text_width("Noise", g.font_size);
                let sz = g.font_size;
                g.g
                    .text("Noise", xc as f64 - w / 2.0, yc as f64 + sz * 0.35, sz);
            }
            WF_AC => {
                let xl = 10;
                let mut pts = Vec::new();
                for i in -xl..=xl {
                    let yy = yc
                        + (0.95
                            * (i as f64 * std::f64::consts::PI / xl as f64).sin()
                            * wl as f64) as i32;
                    pts.push(Pt::new(xc + i, yy));
                }
                g.g.set_line_width(3.0);
                g.g.polyline(&pts);
                g.g.set_line_width(1.0);
            }
            _ => {}
        }
        if g.show_values && self.waveform != WF_NOISE {
            let s = get_short_unit_text(self.frequency, "Hz");
            if self.b.dx == 0 || self.b.dy == 0 {
                self.draw_values(g, &s, CIRCLE_SIZE as f64);
            }
        }
    }

    // Java RailElm.draw; rail_text replaces the drawRail body entirely
    // (AntennaElm overrides drawRail to draw "Ant"); v_text is the displayed
    // voltage for WF_DC/WF_VAR rails.
    pub fn draw_rail(&mut self, g: &mut DrawCtx, rail_text: Option<&str>, v_text: f64) {
        let dn = self.b.dn;
        // Java getRailText() returns null for all these elements, so the
        // lead always stops circleSize short of point2
        let mut w = CIRCLE_SIZE as f64;
        if dn > 0.0 && w > dn * 0.8 {
            w = dn * 0.8;
        }
        let (p1, p2) = (self.b.point1, self.b.point2);
        if dn > 0.0 {
            self.b.lead1 = interp_point(p1, p2, 1.0 - w / dn);
        }
        self.b.set_bbox_w(p1, p2, CIRCLE_SIZE as f64);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        let l1 = self.b.lead1;
        draw_thick_line(g, p1, l1);
        match rail_text {
            Some(rt) => self.draw_rail_text(g, rt),
            None => {
                if self.waveform == WF_SQUARE && (self.b.flags & FLAG_CLOCK) != 0 {
                    self.draw_rail_text(g, "CLK");
                } else if self.waveform == WF_DC || self.waveform == WF_VAR {
                    let s = if v_text.abs() < 1.0 {
                        format!("{} V", fmt_num(v_text, false))
                    } else {
                        get_short_unit_text(v_text, "V")
                    };
                    let s = if v_text > 0.0 { format!("+{}", s) } else { s };
                    self.draw_rail_text(g, &s);
                } else {
                    self.draw_waveform_rail(g);
                }
            }
        }
        self.draw_posts(g);
        let (cur, cc) = (self.b.current, self.b.cur_count);
        self.b.cur_count = self.update_dot_count_cur(g, -cur, cc);
        if !g.drag_elm_active {
            let (p1, l1, cc) = (self.b.point1, self.b.lead1, self.b.cur_count);
            self.draw_dots(g, p1, l1, cc);
        }
    }

    // Java VoltageElm.getInfo with the RailElm "V =" variant
    pub fn get_rail_info(&self, arr: &mut Vec<String>) {
        arr.push(match self.waveform {
            WF_AC => "A/C source".to_string(),
            WF_SQUARE => "square wave gen".to_string(),
            WF_PULSE => "pulse gen".to_string(),
            WF_SAWTOOTH => "sawtooth gen".to_string(),
            WF_TRIANGLE => "triangle gen".to_string(),
            WF_NOISE => "noise gen".to_string(),
            _ => "voltage source".to_string(),
        });
        arr.push(format!("I = {}", get_current_text(self.b.current)));
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
        if self.waveform != WF_DC && self.waveform != WF_VAR && self.waveform != WF_NOISE {
            arr.push(format!("f = {}", get_unit_text(self.frequency, "Hz")));
            arr.push(format!("Vmax = {}", get_voltage_text(self.max_voltage)));
            if self.waveform == WF_AC && self.bias == 0.0 {
                arr.push(format!(
                    "V(rms) = {}",
                    get_voltage_text(self.max_voltage / 1.41421356)
                ));
            }
            if self.bias != 0.0 {
                arr.push(format!("Voff = {}", get_voltage_text(self.bias)));
            } else if self.frequency > 500.0 {
                arr.push(format!(
                    "wavelength = {}",
                    get_unit_text(2.9979e8 / self.frequency, "m")
                ));
            }
        }
        arr.push(format!("P = {}", get_unit_text(self.get_power(), "W")));
    }

    // Java RailElm inherits VoltageElm.getEditInfo/setEditValue
    pub fn get_rail_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value(
                if self.waveform == WF_DC { "Voltage" } else { "Max Voltage" },
                self.max_voltage,
            )),
            1 => Some(EditInfo::choice(
                "Waveform",
                vec![
                    "D/C".into(),
                    "A/C".into(),
                    "Square Wave".into(),
                    "Triangle".into(),
                    "Sawtooth".into(),
                    "Pulse".into(),
                    "Noise".into(),
                ],
                self.waveform.clamp(0, 6) as usize,
            )),
            2 => Some(EditInfo::value("DC Offset (V)", self.bias)),
            _ => {
                if self.waveform == WF_DC || self.waveform == WF_NOISE {
                    return None;
                }
                match n {
                    3 => Some(EditInfo::value("Frequency (Hz)", self.frequency)),
                    4 => Some(EditInfo::value(
                        "Phase Offset (degrees)",
                        self.phase_shift * 180.0 / std::f64::consts::PI,
                    )),
                    5 if self.waveform == WF_PULSE || self.waveform == WF_SQUARE => {
                        Some(EditInfo::value("Duty Cycle", self.duty_cycle * 100.0))
                    }
                    _ => None,
                }
            }
        }
    }

    pub fn set_rail_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        let mut new_dialog = false;
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.max_voltage = *x;
                }
            }
            2 => {
                if let EditValue::Num(x) = v {
                    self.bias = *x;
                }
            }
            3 => {
                // Java adjusts freqTimeZero for continuity using sim.t; the
                // app can do that via freq_time_zero if needed.
                if let EditValue::Num(x) = v {
                    self.frequency = *x;
                }
            }
            1 => {
                if let EditValue::Choice(c) = v {
                    let ow = self.waveform;
                    self.waveform = *c as i32;
                    if self.waveform == WF_DC && ow != WF_DC {
                        new_dialog = true;
                        self.bias = 0.0;
                    } else if self.waveform != ow {
                        new_dialog = true;
                    }
                    if self.waveform == WF_PULSE && ow != WF_PULSE {
                        self.duty_cycle = DEFAULT_PULSE_DUTY;
                    } else if ow == WF_PULSE && self.waveform != WF_PULSE {
                        self.duty_cycle = 0.5;
                    }
                    self.set_points_rail();
                }
            }
            4 => {
                if let EditValue::Num(x) = v {
                    self.phase_shift = *x * std::f64::consts::PI / 180.0;
                }
            }
            5 => {
                if let EditValue::Num(x) = v {
                    self.duty_cycle = *x * 0.01;
                }
            }
            _ => {}
        }
        new_dialog
    }

    // Java VarRailElm.getVoltage: slider position -> output voltage
    pub fn var_rail_voltage(&mut self, slider_value: f64) -> f64 {
        self.frequency = slider_value * (self.max_voltage - self.bias) / 100.0 + self.bias;
        self.frequency
    }
}

impl CircuitElm for RailElm {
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
        ElmKind::Rail
    }
    fn dump_type(&self) -> u32 {
        b'R' as u32
    }
    fn dump_extra(&self) -> String {
        self.dump_extra_rail()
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
    fn is_voltage_like(&self) -> bool {
        true
    }
    fn values_at_end(&self) -> bool {
        true
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.stamp_rail(cx);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.do_step_rail(cx);
    }
    fn step_finished(&mut self, _cx: &mut Cx) {
        self.step_noise();
    }
    fn reset(&mut self) {
        self.reset_rail();
    }

    fn set_points(&mut self) {
        self.set_points_rail();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let v = self.text_voltage();
        self.draw_rail(g, None, v);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.get_rail_info(arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.get_rail_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.set_rail_edit_value(n, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::{dump_elm, Toks};

    #[test]
    fn dump_round_trip() {
        let mut toks = Toks::new("0 40.0 5.0 0.0 0.0 0.5");
        let e = RailElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(dump_elm(&e), "R 112 64 112 144 0 0 40.0 5.0 0.0 0.0 0.5");
    }

    #[test]
    fn cos_flag_becomes_phase_shift() {
        // FLAG_COS (2) must be absorbed into phase_shift = pi/2 and cleared from flags
        let mut toks = Toks::new("1 40.0 5.0 0.0 0.0 0.5");
        let e = RailElm::from_dump(112, 64, 112, 144, 2, &mut toks);
        assert!((e.phase_shift - std::f64::consts::PI / 2.0).abs() < 1e-12);
        assert_eq!(dump_elm(&e), "R 112 64 112 144 0 1 40.0 5.0 0.0 1.5707963267948966 0.5");
    }

    #[test]
    fn new_defaults() {
        let e = RailElm::new(112, 64);
        assert_eq!(dump_elm(&e), "R 112 64 112 64 0 0 40.0 5.0 0.0 0.0 0.5");
    }
}
