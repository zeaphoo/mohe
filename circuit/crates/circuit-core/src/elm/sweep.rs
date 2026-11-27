//! SweepElm (variable-frequency sine source), port of SweepElm.java.

use super::{draw_thick_circle, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::{
    get_current_d_text, get_short_unit_text, get_unit_text, get_voltage_text,
};

pub const FLAG_LOG: u32 = 1;
pub const FLAG_BIDIR: u32 = 2;

const CIRCLE_SIZE: i32 = 17;
const DEFAULT_TIME_STEP: f64 = 5e-6;

pub struct SweepElm {
    pub b: ElmBase,
    pub max_v: f64,
    pub max_f: f64,
    pub min_f: f64,
    pub sweep_time: f64,
    pub frequency: f64,
    fadd: f64,
    fmul: f64,
    freq_time: f64,
    saved_time_step: f64,
    dir: i32,
    v: f64,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl SweepElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = SweepElm {
            b: ElmBase::new(x, y, FLAG_BIDIR, 1),
            max_v: 5.0,
            max_f: 4000.0,
            min_f: 20.0,
            sweep_time: 0.1,
            frequency: 0.0,
            fadd: 0.0,
            fmul: 1.0,
            freq_time: 0.0,
            saved_time_step: DEFAULT_TIME_STEP,
            dir: 1,
            v: 0.0,
        };
        e.reset_inner();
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
        let min_f = toks.next_f64().unwrap_or(20.0);
        let max_f = toks.next_f64().unwrap_or(4000.0);
        let max_v = toks.next_f64().unwrap_or(5.0);
        let sweep_time = toks.next_f64().unwrap_or(0.1);
        let mut e = SweepElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            max_v,
            max_f,
            min_f,
            sweep_time,
            frequency: 0.0,
            fadd: 0.0,
            fmul: 1.0,
            freq_time: 0.0,
            saved_time_step: DEFAULT_TIME_STEP,
            dir: 1,
            v: 0.0,
        };
        e.reset_inner();
        e
    }

    fn set_params(&mut self, time_step: f64) {
        if self.frequency < self.min_f || self.frequency > self.max_f {
            self.frequency = self.min_f;
            self.freq_time = 0.0;
            self.dir = 1;
        }
        if self.b.flags & FLAG_LOG == 0 {
            self.fadd = self.dir as f64 * time_step * (self.max_f - self.min_f) / self.sweep_time;
            self.fmul = 1.0;
        } else {
            self.fadd = 0.0;
            self.fmul = (self.max_f / self.min_f)
                .powf(self.dir as f64 * time_step / self.sweep_time);
        }
        self.saved_time_step = time_step;
    }

    fn reset_inner(&mut self) {
        self.frequency = self.min_f;
        self.freq_time = 0.0;
        self.dir = 1;
        // Java uses sim.timeStep; use the last known (or default) step
        let ts = if self.saved_time_step != 0.0 {
            self.saved_time_step
        } else {
            DEFAULT_TIME_STEP
        };
        self.set_params(ts);
    }
}

impl CircuitElm for SweepElm {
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
        ElmKind::Sweep
    }
    fn dump_type(&self) -> u32 {
        170
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {}",
            fmt_f64(self.min_f),
            fmt_f64(self.max_f),
            fmt_f64(self.max_v),
            fmt_f64(self.sweep_time)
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
    fn values_at_end(&self) -> bool {
        true
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (n0, vs) = (self.b.nodes[0], self.b.volt_source);
        cx.stamp_voltage_source_var(0, n0, vs);
    }

    fn start_iteration(&mut self, cx: &mut Cx) {
        // has timestep been changed?
        if cx.time_step != self.saved_time_step {
            self.set_params(cx.time_step);
        }
        self.v = self.freq_time.sin() * self.max_v;
        self.freq_time += self.frequency * 2.0 * std::f64::consts::PI * cx.time_step;
        self.frequency = self.frequency * self.fmul + self.fadd;
        if self.frequency >= self.max_f && self.dir == 1 {
            if self.b.flags & FLAG_BIDIR != 0 {
                self.fadd = -self.fadd;
                self.fmul = 1.0 / self.fmul;
                self.dir = -1;
            } else {
                self.frequency = self.min_f;
            }
        }
        if self.frequency <= self.min_f && self.dir == -1 {
            self.fadd = -self.fadd;
            self.fmul = 1.0 / self.fmul;
            self.dir = 1;
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let (n0, vs) = (self.b.nodes[0], self.b.volt_source);
        let v = self.v;
        cx.update_voltage_source(0, n0, vs, v);
    }

    // Java SweepElm.reset does not call super.reset
    fn reset(&mut self) {
        self.reset_inner();
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        if dn > 0.0 {
            self.b.lead1 = interp_point(p1, p2, 1.0 - CIRCLE_SIZE as f64 / dn);
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, CIRCLE_SIZE as f64);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        let l1 = self.b.lead1;
        draw_thick_line(g, p1, l1);
        g.g
            .set_color(if self.needs_highlight() { Color::CYAN } else { Color::GRAY });
        self.set_power_color(g);
        let (xc, yc) = (p2.x, p2.y);
        draw_thick_circle(g, xc, yc, CIRCLE_SIZE as f64);
        let wl = 8;
        self.b.adjust_bbox(
            xc - CIRCLE_SIZE,
            yc - CIRCLE_SIZE,
            xc + CIRCLE_SIZE,
            yc + CIRCLE_SIZE,
        );
        let xl = 10;
        // Java animates the sine width from the wall clock when paused
        let mut tm = now_ms() % 2000;
        if tm > 1000 {
            tm = 2000 - tm;
        }
        let mut w = 1.0 + tm as f64 * 0.002;
        if g.sim_running {
            w = 1.0 + 2.0 * (self.frequency - self.min_f) / (self.max_f - self.min_f);
        }
        let mut pts = Vec::new();
        for i in -xl..=xl {
            let yy = yc
                + (0.95 * (i as f64 * std::f64::consts::PI * w / xl as f64).sin() * wl as f64)
                    as i32;
            pts.push(Pt::new(xc + i, yy));
        }
        g.g.set_line_width(3.0);
        g.g.polyline(&pts);
        g.g.set_line_width(1.0);
        if g.show_values {
            let s = get_short_unit_text(self.frequency, "Hz");
            if self.b.dx == 0 || self.b.dy == 0 {
                self.draw_values(g, &s, CIRCLE_SIZE as f64);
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

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(format!(
            "sweep {}",
            if self.b.flags & FLAG_LOG == 0 { "(linear)" } else { "(log)" }
        ));
        arr.push(format!("I = {}", get_current_d_text(self.get_current())));
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
        arr.push(format!("f = {}", get_unit_text(self.frequency, "Hz")));
        arr.push(format!(
            "range = {} .. {}",
            get_unit_text(self.min_f, "Hz"),
            get_unit_text(self.max_f, "Hz")
        ));
        arr.push(format!("time = {}", get_unit_text(self.sweep_time, "s")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Min Frequency (Hz)", self.min_f)),
            1 => Some(EditInfo::value("Max Frequency (Hz)", self.max_f)),
            2 => Some(EditInfo::value("Sweep Time (s)", self.sweep_time)),
            3 => Some(EditInfo::checkbox("Logarithmic", self.b.flags & FLAG_LOG != 0)),
            4 => Some(EditInfo::value("Max Voltage", self.max_v)),
            5 => Some(EditInfo::checkbox("Bidirectional", self.b.flags & FLAG_BIDIR != 0)),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        // Java uses sim.timeStep to limit frequency; use the last known step
        let ts = if self.saved_time_step != 0.0 {
            self.saved_time_step
        } else {
            DEFAULT_TIME_STEP
        };
        let maxfreq = 1.0 / (8.0 * ts);
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.min_f = (*x).min(maxfreq);
                }
            }
            1 => {
                if let EditValue::Num(x) = v {
                    self.max_f = (*x).min(maxfreq);
                }
            }
            2 => {
                if let EditValue::Num(x) = v {
                    self.sweep_time = *x;
                }
            }
            3 => {
                if let EditValue::Bool(cb) = v {
                    self.b.flags &= !FLAG_LOG;
                    if *cb {
                        self.b.flags |= FLAG_LOG;
                    }
                }
            }
            4 => {
                if let EditValue::Num(x) = v {
                    self.max_v = *x;
                }
            }
            5 => {
                if let EditValue::Bool(cb) = v {
                    self.b.flags &= !FLAG_BIDIR;
                    if *cb {
                        self.b.flags |= FLAG_BIDIR;
                    }
                }
            }
            _ => {}
        }
        self.set_params(ts);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::{dump_elm, Toks};

    #[test]
    fn dump_round_trip() {
        let mut toks = Toks::new("20.0 4000.0 5.0 0.1");
        let e = SweepElm::from_dump(112, 64, 112, 144, FLAG_BIDIR, &mut toks);
        assert_eq!(dump_elm(&e), "170 112 64 112 144 2 20.0 4000.0 5.0 0.1");
    }

    #[test]
    fn log_flag_preserved() {
        let mut toks = Toks::new("20.0 4000.0 5.0 0.1");
        let e = SweepElm::from_dump(112, 64, 112, 144, FLAG_LOG | FLAG_BIDIR, &mut toks);
        assert_eq!(dump_elm(&e), "170 112 64 112 144 3 20.0 4000.0 5.0 0.1");
    }

    #[test]
    fn new_defaults() {
        let e = SweepElm::new(112, 64);
        // Java constructor defaults: bidirectional, 20..4000 Hz, 5 V, 0.1 s
        assert_eq!(dump_elm(&e), "170 112 64 112 64 2 20.0 4000.0 5.0 0.1");
    }
}
