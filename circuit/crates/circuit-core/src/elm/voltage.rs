//! VoltageElm (all waveforms), port of VoltageElm.java.

use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, interp_point_off, Pt};

pub const WF_DC: i32 = 0;
pub const WF_AC: i32 = 1;
pub const WF_SQUARE: i32 = 2;
pub const WF_TRIANGLE: i32 = 3;
pub const WF_SAWTOOTH: i32 = 4;
pub const WF_PULSE: i32 = 5;
pub const WF_NOISE: i32 = 6;
pub const WF_VAR: i32 = 7;

const FLAG_COS: u32 = 2;
const FLAG_PULSE_DUTY: u32 = 4;

pub const DEFAULT_PULSE_DUTY: f64 = 1.0 / (2.0 * std::f64::consts::PI);

const CIRCLE_SIZE: i32 = 17;

pub struct VoltageElm {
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

impl VoltageElm {
    pub fn new(x: i32, y: i32, wf: i32) -> Self {
        VoltageElm {
            b: ElmBase::new(x, y, 0, 2),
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
        let mut e = VoltageElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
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
        e.reset();
        e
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

    // Java uses sim.random; deterministic xorshift64* substitute
    fn next_noise(&mut self) -> f64 {
        let mut x = self.noise_seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.noise_seed = x;
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn draw_waveform(&mut self, g: &mut DrawCtx, center: Pt) {
        use super::draw_thick_line;
        let select_color = Color::CYAN;
        g.g
            .set_color(if self.needs_highlight() { select_color } else { Color::GRAY });
        self.set_power_color(g);
        let xc = center.x;
        let yc = center.y;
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
                    select_color
                } else {
                    g.white_color()
                });
                self.set_power_color(g);
                let w = g.g.text_width("Noise", g.font_size);
                g.g.text("Noise", xc as f64 - w / 2.0, yc as f64, g.font_size);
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
            let s = crate::unitfmt::get_short_unit_text(self.frequency, "Hz");
            if self.b.dx == 0 || self.b.dy == 0 {
                self.draw_values(g, &s, CIRCLE_SIZE as f64);
            }
        }
    }
}

impl CircuitElm for VoltageElm {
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
        ElmKind::Voltage
    }
    fn dump_type(&self) -> u32 {
        'v' as u32
    }
    fn dump_extra(&self) -> String {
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

    fn voltage_source_count(&self) -> usize {
        1
    }
    fn stamp(&mut self, cx: &mut Cx) {
        let (n0, n1, vs) = (self.b.nodes[0], self.b.nodes[1], self.b.volt_source);
        if self.waveform == WF_DC {
            let v = self.get_voltage(cx);
            cx.stamp_voltage_source(n0, n1, vs, v);
        } else {
            cx.stamp_voltage_source_var(n0, n1, vs);
        }
    }
    fn do_step(&mut self, cx: &mut Cx) {
        if self.waveform != WF_DC {
            let v = self.get_voltage(cx);
            let (n0, n1, vs) = (self.b.nodes[0], self.b.nodes[1], self.b.volt_source);
            cx.update_voltage_source(n0, n1, vs, v);
        }
    }
    fn step_finished(&mut self, _cx: &mut Cx) {
        if self.waveform == WF_NOISE {
            let u = self.next_noise();
            self.noise_value = (u * 2.0 - 1.0) * self.max_voltage + self.bias;
        }
    }
    fn reset(&mut self) {
        self.freq_time_zero = 0.0;
        self.b.cur_count = 0.0;
    }
    fn get_power(&self) -> f64 {
        -self.get_voltage_diff() * self.b.current
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[1] - self.b.volts[0]
    }
    fn is_voltage_like(&self) -> bool {
        true
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let len = if self.waveform == WF_DC || self.waveform == WF_VAR {
            8.0
        } else {
            (CIRCLE_SIZE * 2) as f64
        };
        self.b.calc_leads(len);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (x, y, x2, y2) = (self.b.x, self.b.y, self.b.x2, self.b.y2);
        self.b.set_bbox(x, y, x2, y2);
        let (p1, p2, l1, l2) = (self.b.point1, self.b.point2, self.b.lead1, self.b.lead2);
        self.draw_2_leads(g);
        if self.waveform == WF_DC {
            let v0 = self.b.volts[0];
            self.set_voltage_color(g, v0);
            self.set_power_color(g);
            let (ps1, ps2) = interp_point2(l1, l2, 0.0, 10.0);
            super::draw_thick_line(g, ps1, ps2);
            let v1 = self.b.volts[1];
            self.set_voltage_color(g, v1);
            self.set_power_color(g);
            let hs = 16.0;
            self.b.set_bbox_w(p1, p2, hs);
            let (ps1, ps2) = interp_point2(l1, l2, 1.0, hs);
            super::draw_thick_line(g, ps1, ps2);
        } else {
            self.b.set_bbox_w(p1, p2, CIRCLE_SIZE as f64);
            let ps1 = interp_point(l1, l2, 0.5);
            self.draw_waveform(g, ps1);
            let inds = if self.bias > 0.0 || (self.bias == 0.0 && self.waveform == WF_PULSE) {
                "+"
            } else {
                "*"
            };
            g.g.set_color(Color::WHITE);
            let dn = self.b.dn;
            let mut plus_point = interp_point_off(
                p1,
                p2,
                (dn / 2.0 + CIRCLE_SIZE as f64 + 4.0) / dn,
                10.0 * self.b.dsign as f64,
            );
            plus_point.y += 4;
            let w = g.g.text_width(inds, g.font_size);
            g.g.text(
                inds,
                plus_point.x as f64 - w / 2.0,
                plus_point.y as f64,
                g.font_size,
            );
        }
        self.update_dot_count(g);
        if !g.drag_elm_active {
            let cc = self.b.cur_count;
            if self.waveform == WF_DC {
                self.draw_dots(g, p1, p2, cc);
            } else {
                self.draw_dots(g, p1, l1, cc);
                self.draw_dots(g, p2, l2, -cc);
            }
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        use crate::unitfmt::{get_current_text, get_unit_text, get_voltage_text};
        arr.push(match self.waveform {
            WF_AC => "A/C source".to_string(),
            WF_SQUARE => "square wave gen".to_string(),
            WF_PULSE => "pulse gen".to_string(),
            WF_SAWTOOTH => "sawtooth gen".to_string(),
            WF_TRIANGLE => "triangle gen".to_string(),
            WF_NOISE => "noise gen".to_string(),
            _ => "voltage source".to_string(),
        });
        arr.push(format!("I = {}", get_current_text(self.get_current())));
        arr.push(format!("Vd = {}", get_voltage_text(self.get_voltage_diff())));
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

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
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
                self.waveform as usize,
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

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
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
                // frequency continuity adjustment needs sim.t; done by app via
                // set_frequency_with_time if needed. Here just set it.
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
                    self.set_points();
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
}
