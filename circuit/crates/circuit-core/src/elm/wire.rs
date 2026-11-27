//! WireElm, port of WireElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::unitfmt::{get_current_d_text, get_short_unit_text, get_voltage_text};

pub const FLAG_SHOWCURRENT: u32 = 1;
pub const FLAG_SHOWVOLTAGE: u32 = 2;

pub struct WireElm {
    pub b: ElmBase,
    pub has_wire_info: bool,
}

impl WireElm {
    pub fn new(x: i32, y: i32) -> Self {
        WireElm {
            b: ElmBase::new(x, y, 0, 2),
            has_wire_info: false,
        }
    }
    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32) -> Self {
        WireElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            has_wire_info: false,
        }
    }
    pub fn must_show_current(&self) -> bool {
        self.b.flags & FLAG_SHOWCURRENT != 0
    }
    pub fn must_show_voltage(&self) -> bool {
        self.b.flags & FLAG_SHOWVOLTAGE != 0
    }
}

impl CircuitElm for WireElm {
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
        ElmKind::Wire
    }
    fn dump_type(&self) -> u32 {
        b'w' as u32
    }
    fn is_wire(&self) -> bool {
        true
    }
    fn stamp(&mut self, _cx: &mut Cx) {}
    fn get_power(&self) -> f64 {
        0.0
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2, v0) = (self.b.point1, self.b.point2, self.b.volts[0]);
        self.set_voltage_color(g, v0);
        draw_thick_line(g, p1, p2);
        self.update_dot_count(g);
        let cc = self.b.cur_count;
        self.draw_dots(g, p1, p2, cc);
        self.b.set_bbox_w(p1, p2, 3.0);
        let mut s = String::new();
        if self.must_show_current() {
            s = get_short_unit_text(self.get_current().abs(), "A");
        }
        if self.must_show_voltage() {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(&get_short_unit_text(v0, "V"));
        }
        self.draw_values(g, &s, 4.0);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("wire".to_string());
        arr.push(format!("I = {}", get_current_d_text(self.get_current())));
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::checkbox("Show Current", self.must_show_current())),
            1 => Some(EditInfo::checkbox("Show Voltage", self.must_show_voltage())),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Bool(state) = v {
            if n == 0 {
                if *state {
                    self.b.flags |= FLAG_SHOWCURRENT;
                } else {
                    self.b.flags &= !FLAG_SHOWCURRENT;
                }
            }
            if n == 1 {
                if *state {
                    self.b.flags |= FLAG_SHOWVOLTAGE;
                } else {
                    self.b.flags &= !FLAG_SHOWVOLTAGE;
                }
            }
        }
        false
    }
}
