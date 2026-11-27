//! TestPointElm (single-terminal meter), port of TestPointElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::{format as fmt_num, get_unit_text, get_voltage_text};

// meter types (Java TP_*), same numbering as probe.rs
pub const TP_VOL: i32 = 0;
pub const TP_RMS: i32 = 1;
pub const TP_MAX: i32 = 2;
pub const TP_MIN: i32 = 3;
pub const TP_P2P: i32 = 4;
pub const TP_BIN: i32 = 5;
pub const TP_FRQ: i32 = 6;
pub const TP_PER: i32 = 7;
pub const TP_PWI: i32 = 8;
pub const TP_DUT: i32 = 9;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub struct TestPointElm {
    pub b: ElmBase,
    pub meter: i32,
    rms_v: f64,
    total: f64,
    count: f64,
    max_v: f64,
    last_max_v: f64,
    min_v: f64,
    last_min_v: f64,
    frequency: f64,
    period: f64,
    binary_level: f64,
    pulse_width: f64,
    duty_cycle: f64,
    selected_value: f64,
    increasing_v: bool,
    decreasing_v: bool,
    zerocount: i32,
    period_start: i64,
    pulse_start: i64,
    // Cx has no timeStepCount; guard duplicate step_finished calls by time
    last_t: f64,
}

impl TestPointElm {
    pub fn new(x: i32, y: i32) -> Self {
        TestPointElm {
            b: ElmBase::new(x, y, 0, 1),
            meter: TP_VOL,
            rms_v: 0.0,
            total: 0.0,
            count: 0.0,
            max_v: 0.0,
            last_max_v: 0.0,
            min_v: 0.0,
            last_min_v: 0.0,
            frequency: 0.0,
            period: 0.0,
            binary_level: 0.0,
            pulse_width: 0.0,
            duty_cycle: 0.0,
            selected_value: 0.0,
            increasing_v: true,
            decreasing_v: true,
            zerocount: 0,
            period_start: 0,
            pulse_start: 0,
            last_t: -1.0,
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
        let mut e = TestPointElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 1);
        e.meter = toks.next_i32().unwrap_or(TP_VOL);
        e
    }

    fn value_string(&self) -> String {
        match self.meter {
            TP_VOL => get_unit_text(self.b.volts[0], "V"),
            TP_RMS => get_unit_text(self.rms_v, "V(rms)"),
            TP_MAX => get_unit_text(self.last_max_v, "Vpk"),
            TP_MIN => get_unit_text(self.last_min_v, "Vmin"),
            TP_P2P => get_unit_text(self.last_max_v - self.last_min_v, "Vp2p"),
            TP_BIN => format!("{:.1}", self.binary_level),
            TP_FRQ => get_unit_text(self.frequency, "Hz"),
            // Java TP_PER leaves the previous string in draw
            TP_PER => "TP".to_string(),
            TP_PWI => get_unit_text(self.pulse_width, "S"),
            TP_DUT => fmt_num(self.duty_cycle, false),
            _ => String::new(),
        }
    }
}

impl CircuitElm for TestPointElm {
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
        ElmKind::TestPoint
    }
    fn dump_type(&self) -> u32 {
        368
    }
    fn dump_extra(&self) -> String {
        format!("{}", self.meter)
    }

    fn post_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }
    // Java getScopeValue ignores the selector and returns selectedValue
    fn get_scope_value(&self, _x: usize) -> f64 {
        self.selected_value
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.lead1 = Pt::new(0, 0);
    }

    fn reset(&mut self) {
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
        self.last_t = -1.0;
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        // Java guards with sim.timeStepCount
        if cx.t == self.last_t {
            return;
        }
        self.last_t = cx.t;
        let v = self.b.volts[0];
        self.count += 1.0; // how many counts are in a cycle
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
            self.pulse_width = (now - self.pulse_start) as f64;
            if period_length != 0 {
                self.duty_cycle = self.pulse_width / period_length as f64;
            }
            self.min_v = v; // track minimum value with V
            self.increasing_v = false;
            self.decreasing_v = true;

            // rms data
            self.total /= self.count;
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
            self.total /= self.count;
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
        self.selected_value = match self.meter {
            TP_VOL => v,
            TP_RMS => self.rms_v,
            TP_MAX => self.last_max_v,
            TP_MIN => self.last_min_v,
            TP_P2P => self.last_max_v - self.last_min_v,
            TP_BIN => self.binary_level,
            TP_FRQ => self.frequency,
            TP_PER => self.period,
            TP_PWI => self.pulse_width,
            TP_DUT => self.duty_cycle,
            _ => 0.0,
        };
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let selected = self.needs_highlight();
        let sz = 14.0;
        g.g.set_color(if selected { Color::CYAN } else { g.white_color() });
        let s = "TP";
        let w = g.g.text_width(s, sz);
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        if dn > 0.0 {
            self.b.lead1 = interp_point(p1, p2, 1.0 - ((w / 2.0 + 8.0) as i32) as f64 / dn);
        }
        let l1 = self.b.lead1;
        self.b.set_bbox_w(p1, l1, 0.0);
        let (x2, y2) = (self.b.x2, self.b.y2);
        g.g.text(s, x2 as f64 - w / 2.0, y2 as f64 + sz * 0.35, sz);
        // draw selected value
        let s = self.value_string();
        let w = g.g.text_width(&s, sz);
        g.g.text(s.as_str(), x2 as f64 - w / 2.0, (y2 + 12) as f64 + sz * 0.35, sz);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        if selected {
            g.g.set_color(Color::CYAN);
        }
        draw_thick_line(g, p1, l1);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("Test Point".to_string());
        arr.push(match self.meter {
            TP_VOL => format!("V = {}", get_voltage_text(self.b.volts[0])),
            TP_RMS => format!("V(rms) = {}", get_unit_text(self.rms_v, "V")),
            TP_MAX => format!("Vmax = {}", get_unit_text(self.last_max_v, "Vpk")),
            TP_MIN => format!("Vmin = {}", get_unit_text(self.last_min_v, "Vmin")),
            TP_P2P => format!(
                "Vp2p = {}",
                get_unit_text(self.last_max_v - self.last_min_v, "Vp2p")
            ),
            TP_BIN => format!("Binary:{:.1}", self.binary_level),
            TP_FRQ => format!("Freq = {}", get_unit_text(self.frequency, "Hz")),
            // TODO(paragraph): Java converts with sim.maxTimeStep/getIterCount,
            // which are not available here; period/pulseWidth are in ms.
            TP_PER => format!("Period = {}", get_unit_text(self.period * 1e-3, "S")),
            TP_PWI => format!("Pulse width = {}", get_unit_text(self.pulse_width * 1e-3, "S")),
            TP_DUT => format!("Duty cycle = {}", fmt_num(self.duty_cycle, false)),
            _ => String::new(),
        });
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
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
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Choice(i) = v {
                self.meter = *i as i32;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::{dump_elm, Toks};

    #[test]
    fn dump_round_trip() {
        let mut toks = Toks::new("3");
        let e = TestPointElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(e.meter, TP_MIN);
        assert_eq!(dump_elm(&e), "368 112 64 112 144 0 3");
    }

    #[test]
    fn new_defaults() {
        let e = TestPointElm::new(112, 64);
        // Java constructor default: TP_VOL (0)
        assert_eq!(dump_elm(&e), "368 112 64 112 64 0 0");
    }
}
