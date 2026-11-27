//! AmmeterElm (in-line current meter, zero-volt voltage source),
//! port of AmmeterElm.java.

use super::{calc_arrow, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::{get_unit_text, get_unit_text_with_scale};

pub const FLAG_SHOWCURRENT: u32 = 1;

pub const AM_VOL: i32 = 0; // plain current
pub const AM_RMS: i32 = 1;

pub struct AmmeterElm {
    pub b: ElmBase,
    pub meter: i32,
    pub scale: i32,
    rms_i: f64,
    total: f64,
    count: f64,
    max_i: f64,
    last_max_i: f64,
    min_i: f64,
    last_min_i: f64,
    selected_value: f64,
    increasing_i: bool,
    decreasing_i: bool,
    zerocount: i32,
    arrow: Vec<Pt>,
}

impl AmmeterElm {
    pub fn new(x: i32, y: i32) -> Self {
        AmmeterElm {
            b: ElmBase::new(x, y, FLAG_SHOWCURRENT, 2),
            meter: AM_VOL,
            scale: 0, // SCALE_AUTO
            rms_i: 0.0,
            total: 0.0,
            count: 0.0,
            max_i: 0.0,
            last_max_i: 0.0,
            min_i: 0.0,
            last_min_i: 0.0,
            selected_value: 0.0,
            increasing_i: true,
            decreasing_i: true,
            zerocount: 0,
            arrow: Vec::new(),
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
        let mut e = AmmeterElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.meter = toks.next_i32().unwrap_or(AM_VOL);
        e.scale = toks.next_i32().unwrap_or(0);
        e
    }
}

impl CircuitElm for AmmeterElm {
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
        ElmKind::Ammeter
    }
    fn dump_type(&self) -> u32 {
        370
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", self.meter, self.scale)
    }

    fn voltage_source_count(&self) -> usize {
        1
    }
    fn is_wire(&self) -> bool {
        true
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }
    fn get_power(&self) -> f64 {
        0.0
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (n0, n1, vs) = (self.b.nodes[0], self.b.nodes[1], self.b.volt_source);
        cx.stamp_voltage_source(n0, n1, vs, 0.0);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let (p1, p2) = (self.b.point1, self.b.point2);
        let mid = interp_point(p1, p2, 0.6);
        self.arrow = calc_arrow(p1, mid, 14.0, 7.0);
    }

    fn step_finished(&mut self, _cx: &mut Cx) {
        let current = self.b.current;
        self.count += 1.0; // how many counts are in a cycle
        self.total += current * current; // sum of squares
        if current > self.max_i && self.increasing_i {
            self.max_i = current;
            self.increasing_i = true;
            self.decreasing_i = false;
        }
        // change of direction, I now going down - at start of waveform
        if current < self.max_i && self.increasing_i {
            self.last_max_i = self.max_i; // capture last maximum
            self.min_i = current; // track minimum value
            self.increasing_i = false;
            self.decreasing_i = true;

            // rms data
            self.total /= self.count;
            self.rms_i = self.total.sqrt();
            if self.rms_i.is_nan() {
                self.rms_i = 0.0;
            }
            self.count = 0.0;
            self.total = 0.0;
        }
        if current < self.min_i && self.decreasing_i {
            // I going down, track minimum value
            self.min_i = current;
            self.increasing_i = false;
            self.decreasing_i = true;
        }
        // change of direction, I now going up
        if current > self.min_i && self.decreasing_i {
            self.last_min_i = self.min_i; // capture last minimum
            self.max_i = current;
            self.increasing_i = true;
            self.decreasing_i = false;

            // rms data
            self.total /= self.count;
            self.rms_i = self.total.sqrt();
            if self.rms_i.is_nan() {
                self.rms_i = 0.0;
            }
            self.count = 0.0;
            self.total = 0.0;
        }
        // need to zero the rms value if it stays at 0 for a while
        if current == 0.0 {
            self.zerocount += 1;
            if self.zerocount > 5 {
                self.total = 0.0;
                self.rms_i = 0.0;
                self.max_i = 0.0;
                self.min_i = 0.0;
            }
        } else {
            self.zerocount = 0;
        }
        self.selected_value = match self.meter {
            AM_VOL => current,
            AM_RMS => self.rms_i,
            _ => 0.0,
        };
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        draw_thick_line(g, p1, p2);
        g.g.fill_polygon(&self.arrow);
        self.do_dots(g);
        self.b.set_bbox_w(p1, p2, 3.0);
        let s = match self.meter {
            AM_VOL => get_unit_text_with_scale(self.get_current(), "A", self.scale),
            AM_RMS => get_unit_text_with_scale(self.rms_i, "A(rms)", self.scale),
            _ => "A".to_string(),
        };
        self.draw_values(g, &s, 4.0);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("Ammeter".to_string());
        arr.push(match self.meter {
            AM_VOL => format!("I = {}", get_unit_text(self.b.current, "A")),
            AM_RMS => format!("Irms = {}", get_unit_text(self.rms_i, "A")),
            _ => String::new(),
        });
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::choice(
                "Value",
                vec!["Current".into(), "RMS Current".into()],
                self.meter.max(0) as usize,
            )),
            1 => Some(EditInfo::choice(
                "Scale",
                vec!["Auto".into(), "A".into(), "mA".into(), "\u{00b5}A".into()],
                self.scale.max(0) as usize,
            )),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Choice(i) = v {
                    self.meter = *i as i32;
                }
            }
            1 => {
                if let EditValue::Choice(i) = v {
                    self.scale = *i as i32;
                }
            }
            _ => {}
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
        let mut toks = Toks::new("1 2");
        let e = AmmeterElm::from_dump(112, 64, 176, 64, FLAG_SHOWCURRENT, &mut toks);
        assert_eq!(e.meter, 1);
        assert_eq!(e.scale, 2);
        assert_eq!(dump_elm(&e), "370 112 64 176 64 1 1 2");
    }

    #[test]
    fn new_defaults() {
        let e = AmmeterElm::new(112, 64);
        // Java constructor defaults: meter AM_VOL (0), scale 0
        assert_eq!(dump_elm(&e), "370 112 64 112 64 1 0 0");
    }
}
