//! DataRecorderElm (records node voltage history for export),
//! port of DataRecorderElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::get_voltage_text;

pub const DEFAULT_DATA_COUNT: usize = 10240;

pub struct DataRecorderElm {
    pub b: ElmBase,
    pub data_count: usize,
    pub data: Vec<f64>,
    pub data_ptr: usize,
    pub data_full: bool,
    // Cx has no timeStepCount; guard duplicate step_finished calls by time
    last_t: f64,
}

impl DataRecorderElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = DataRecorderElm {
            b: ElmBase::new(x, y, 0, 1),
            data_count: 0,
            data: Vec::new(),
            data_ptr: 0,
            data_full: false,
            last_t: -1.0,
        };
        e.set_data_count(DEFAULT_DATA_COUNT);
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
        let mut e = DataRecorderElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            data_count: 0,
            data: Vec::new(),
            data_ptr: 0,
            data_full: false,
            last_t: -1.0,
        };
        let ct = toks.next_i32().unwrap_or(DEFAULT_DATA_COUNT as i32);
        e.set_data_count(ct.max(1) as usize);
        e
    }

    pub fn set_data_count(&mut self, ct: usize) {
        self.data_count = ct;
        self.data = vec![0.0; ct];
        self.data_ptr = 0;
        self.data_full = false;
    }

    // Java getEditInfo(1) builds this string and offers a download link.
    // TODO(paragraph): the UI layer should expose this as an export action.
    pub fn get_data_text(&self, time_step: f64) -> String {
        let mut s = format!("# time step = {} sec\n", time_step);
        if self.data_full {
            for i in 0..self.data_count {
                s.push_str(&crate::dump::fmt_f64(self.data[(i + self.data_ptr) % self.data_count]));
                s.push('\n');
            }
        } else {
            for item in self.data.iter().take(self.data_ptr) {
                s.push_str(&crate::dump::fmt_f64(*item));
                s.push('\n');
            }
        }
        s
    }
}

impl CircuitElm for DataRecorderElm {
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
        ElmKind::DataRecorder
    }
    fn dump_type(&self) -> u32 {
        210
    }
    fn dump_extra(&self) -> String {
        format!("{}", self.data_count)
    }

    fn post_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }

    fn reset(&mut self) {
        self.data_ptr = 0;
        self.data_full = false;
        self.last_t = -1.0;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.lead1 = Pt::new(0, 0);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        // Java guards with sim.timeStepCount
        if cx.t == self.last_t {
            return;
        }
        self.last_t = cx.t;
        let v = self.b.volts[0];
        if self.data_count == 0 {
            return;
        }
        self.data[self.data_ptr] = v;
        self.data_ptr += 1;
        if self.data_ptr >= self.data_count {
            self.data_ptr = 0;
            self.data_full = true;
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let selected = self.needs_highlight();
        let sz = 14.0;
        g.g.set_color(if selected { Color::CYAN } else { g.white_color() });
        let s = "export";
        let w = g.g.text_width(s, sz);
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        if dn > 0.0 {
            self.b.lead1 = interp_point(p1, p2, 1.0 - ((w / 2.0 + 8.0) as i32) as f64 / dn);
        }
        let l1 = self.b.lead1;
        self.b.set_bbox_w(p1, l1, 0.0);
        let (x2, y2) = (self.b.x2, self.b.y2);
        g.g.text(s, x2 as f64 - w / 2.0, y2 as f64 + sz * 0.35, sz);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        if selected {
            g.g.set_color(Color::CYAN);
        }
        draw_thick_line(g, p1, l1);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("data export".to_string());
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
        let recorded = if self.data_full { self.data_count } else { self.data_ptr };
        arr.push(format!("{}/{}", recorded, self.data_count));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("# of Data Points", self.data_count as f64))
        } else {
            // Java n==1 is a download link widget; see get_data_text
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                if *x > 0.0 {
                    self.set_data_count(*x as usize);
                }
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
        let mut toks = Toks::new("4096");
        let e = DataRecorderElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(e.data_count, 4096);
        assert_eq!(e.data.len(), 4096);
        assert_eq!(dump_elm(&e), "210 112 64 112 144 0 4096");
    }

    #[test]
    fn new_defaults() {
        let e = DataRecorderElm::new(112, 64);
        // Java constructor default: 10240 data points
        assert_eq!(dump_elm(&e), "210 112 64 112 64 0 10240");
    }
}
