//! ProbeElm (voltmeter), port of ProbeElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point_off, Pt};
use crate::unitfmt::{format as fmt_num, get_unit_text, get_unit_text_with_scale, get_voltage_text};

pub const FLAG_SHOWVOLTAGE: u32 = 1;

// meter types (Java TP_*)
pub const TP_VOL: i32 = 0;
pub const TP_RMS: i32 = 1;
pub const TP_MAX: i32 = 2;
pub const TP_MIN: i32 = 3;
pub const TP_P2P: i32 = 4;
pub const TP_BIN: i32 = 5;
pub const TP_FRQ: i32 = 6;
pub const TP_PER: i32 = 7;
pub const TP_PWI: i32 = 8;
pub const TP_DUT: i32 = 9; // mark to space ratio

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub struct ProbeElm {
    pub b: ElmBase,
    pub meter: i32,
    pub scale: i32,
    rms_v: f64,
    total: f64,
    count: f64,
    binary_level: f64,
    zerocount: i32,
    max_v: f64,
    last_max_v: f64,
    min_v: f64,
    last_min_v: f64,
    frequency: f64,
    period: f64,
    pulse_width: f64,
    duty_cycle: f64,
    increasing_v: bool,
    decreasing_v: bool,
    period_start: i64,
    pulse_start: i64,
    center: Pt,
}

impl ProbeElm {
    pub fn new(x: i32, y: i32) -> Self {
        ProbeElm {
            b: ElmBase::new(x, y, FLAG_SHOWVOLTAGE, 2),
            meter: TP_VOL,
            scale: 0,
            rms_v: 0.0,
            total: 0.0,
            count: 0.0,
            binary_level: 0.0,
            zerocount: 0,
            max_v: 0.0,
            last_max_v: 0.0,
            min_v: 0.0,
            last_min_v: 0.0,
            frequency: 0.0,
            period: 0.0,
            pulse_width: 0.0,
            duty_cycle: 0.0,
            increasing_v: true,
            decreasing_v: true,
            period_start: 0,
            pulse_start: 0,
            center: Pt::new(x, y),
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
        let mut e = ProbeElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            meter: TP_VOL,
            scale: 0,
            rms_v: 0.0,
            total: 0.0,
            count: 0.0,
            binary_level: 0.0,
            zerocount: 0,
            max_v: 0.0,
            last_max_v: 0.0,
            min_v: 0.0,
            last_min_v: 0.0,
            frequency: 0.0,
            period: 0.0,
            pulse_width: 0.0,
            duty_cycle: 0.0,
            increasing_v: true,
            decreasing_v: true,
            period_start: 0,
            pulse_start: 0,
            center: Pt::new(x, y),
        };
        if let Some(m) = toks.next_i32() {
            e.meter = m;
        }
        if let Some(s) = toks.next_i32() {
            e.scale = s;
        }
        e
    }

    fn must_show_voltage(&self) -> bool {
        self.b.flags & FLAG_SHOWVOLTAGE != 0
    }
}

impl CircuitElm for ProbeElm {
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
        ElmKind::Probe
    }
    fn dump_type(&self) -> u32 {
        b'p' as u32
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", self.meter, self.scale)
    }

    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }

    fn reset(&mut self) {
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
        self.rms_v = 0.0;
        self.total = 0.0;
        self.count = 0.0;
        self.binary_level = 0.0;
        self.zerocount = 0;
        self.max_v = 0.0;
        self.last_max_v = 0.0;
        self.min_v = 0.0;
        self.last_min_v = 0.0;
        self.frequency = 0.0;
        self.period = 0.0;
        self.pulse_width = 0.0;
        self.duty_cycle = 0.0;
    }

    fn step_finished(&mut self, _cx: &mut Cx) {
        self.count += 1.0; // how many counts are in a cycle
        let v = self.get_voltage_diff();
        self.total += v * v; // sum of squares

        self.binary_level = if v < 2.5 { 0.0 } else { 1.0 };

        // V going up, track maximum value
        if v > self.max_v && self.increasing_v {
            self.max_v = v;
            self.increasing_v = true;
            self.decreasing_v = false;
        }
        // change of direction, V now going down - at start of waveform
        if v < self.max_v && self.increasing_v {
            self.last_max_v = self.max_v; // capture last maximum
            let now = now_ms();
            let period_length = now - self.period_start;
            self.period_start = now;
            self.period = period_length as f64;
            let pulse_width = now - self.pulse_start;
            self.pulse_width = pulse_width as f64;
            if period_length != 0 {
                self.duty_cycle = pulse_width as f64 / period_length as f64;
            }
            self.min_v = v; // track minimum value with V
            self.increasing_v = false;
            self.decreasing_v = true;

            // rms data
            self.total = self.total / self.count;
            self.rms_v = self.total.sqrt();
            if self.rms_v.is_nan() {
                self.rms_v = 0.0;
            }
            self.count = 0.0;
            self.total = 0.0;
        }
        if v < self.min_v && self.decreasing_v {
            // V going down, track minimum value with V
            self.min_v = v;
            self.increasing_v = false;
            self.decreasing_v = true;
        }
        // change of direction, V now going up
        if v > self.min_v && self.decreasing_v {
            self.last_min_v = self.min_v; // capture last minimum
            self.pulse_start = now_ms();
            self.max_v = v;
            self.increasing_v = true;
            self.decreasing_v = false;

            // rms data
            self.total = self.total / self.count;
            self.rms_v = self.total.sqrt();
            if self.rms_v.is_nan() {
                self.rms_v = 0.0;
            }
            self.count = 0.0;
            self.total = 0.0;
        }
        // need to zero the rms value if it stays at 0 for a while
        if v == 0.0 {
            self.zerocount += 1;
            if self.zerocount > 5 {
                self.total = 0.0;
                self.rms_v = 0.0;
                self.max_v = 0.0;
                self.min_v = 0.0;
            }
        } else {
            self.zerocount = 0;
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.center = interp_point(self.b.point1, self.b.point2, 0.5);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 8.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        let selected = self.needs_highlight();
        let len = if selected || g.drag_elm_active || self.must_show_voltage() {
            16.0
        } else {
            self.b.dn - 32.0
        };
        self.b.calc_leads(len);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        self.set_voltage_color(g, self.b.volts[0]);
        if selected {
            g.g.set_color(Color::CYAN);
        }
        draw_thick_line(g, p1, l1);
        self.set_voltage_color(g, self.b.volts[1]);
        if selected {
            g.g.set_color(Color::CYAN);
        }
        draw_thick_line(g, l2, p2);
        let sz = 14.0;
        if self.must_show_voltage() {
            let s = match self.meter {
                TP_VOL => get_unit_text_with_scale(self.get_voltage_diff(), "V", self.scale),
                TP_RMS => get_unit_text_with_scale(self.rms_v, "V(rms)", self.scale),
                TP_MAX => get_unit_text_with_scale(self.last_max_v, "Vpk", self.scale),
                TP_MIN => get_unit_text_with_scale(self.last_min_v, "Vmin", self.scale),
                TP_P2P => {
                    get_unit_text_with_scale(self.last_max_v - self.last_min_v, "Vp2p", self.scale)
                }
                TP_BIN => format!("{:.1}", self.binary_level),
                TP_FRQ => get_unit_text(self.frequency, "Hz"),
                TP_PWI => get_unit_text(self.pulse_width, "S"),
                TP_DUT => fmt_num(self.duty_cycle, false),
                _ => String::new(),
            };
            self.draw_values(g, &s, 4.0);
        }
        g.g.set_color(g.white_color());
        let mut plus_point = interp_point_off(
            p1,
            p2,
            (self.b.dn / 2.0 - len / 2.0 - 4.0) / self.b.dn,
            -10.0 * self.b.dsign as f64,
        );
        if self.b.y2 > self.b.y {
            plus_point.y += 4;
        }
        if self.b.y > self.b.y2 {
            plus_point.y += 3;
        }
        let w = g.g.text_width("+", sz);
        g.g.text("+", plus_point.x as f64 - w / 2.0, plus_point.y as f64, sz);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("voltmeter".to_string());
        arr.push(format!("Vd = {}", get_voltage_text(self.get_voltage_diff())));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::checkbox("Show Value", self.must_show_voltage()))
        } else if n == 1 {
            Some(EditInfo::choice(
                "Value",
                vec![
                    "Voltage".into(),
                    "RMS Voltage".into(),
                    "Max Voltage".into(),
                    "Min Voltage".into(),
                    "P2P Voltage".into(),
                    "Binary Value".into(),
                ],
                self.meter.max(0) as usize,
            ))
        } else if n == 2 {
            Some(EditInfo::choice(
                "Scale",
                vec!["Auto".into(), "V".into(), "mV".into(), "\u{00b5}V".into()],
                self.scale.max(0) as usize,
            ))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Bool(b) = v {
                if *b {
                    self.b.flags = FLAG_SHOWVOLTAGE;
                } else {
                    self.b.flags &= !FLAG_SHOWVOLTAGE;
                }
            }
        } else if n == 1 {
            if let EditValue::Choice(i) = v {
                self.meter = *i as i32;
            }
        } else if n == 2 {
            if let EditValue::Choice(i) = v {
                self.scale = *i as i32;
            }
        }
        false
    }
}
