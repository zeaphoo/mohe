//! LogicInputElm, port of LogicInputElm.java (extends SwitchElm in Java).

use super::switch_elm::SwitchElm;
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Rect};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub const FLAG_TERNARY: u32 = 1;
pub const FLAG_NUMERIC: u32 = 2;

pub struct LogicInputElm {
    pub sw: SwitchElm,
    pub hi_v: f64,
    pub lo_v: f64,
}

impl LogicInputElm {
    pub fn new(x: i32, y: i32) -> Self {
        LogicInputElm {
            sw: SwitchElm::with_momentary(x, y, false),
            hi_v: 5.0,
            lo_v: 0.0,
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
        // SwitchElm undump consumes the position/momentary tokens first
        let mut sw = SwitchElm::from_dump(x, y, x2, y2, f, toks);
        let hi_v = toks.next_f64().unwrap_or(5.0);
        let lo_v = toks.next_f64().unwrap_or(0.0);
        if f & FLAG_TERNARY != 0 {
            sw.pos_count = 3;
        }
        LogicInputElm { sw, hi_v, lo_v }
    }

    pub fn is_ternary(&self) -> bool {
        self.sw.b.flags & FLAG_TERNARY != 0
    }
    pub fn is_numeric(&self) -> bool {
        self.sw.b.flags & (FLAG_TERNARY | FLAG_NUMERIC) != 0
    }

    // Java CirSim.mouseDown increments position on click
    pub fn toggle(&mut self) {
        self.sw.toggle();
    }

    // Java getSwitchRect (click target for toggling)
    pub fn switch_rect(&self) -> Rect {
        let (x2, y2) = (self.sw.b.x2, self.sw.b.y2);
        Rect::new(x2 - 10, y2 - 10, 20, 20)
    }
}

impl CircuitElm for LogicInputElm {
    fn base(&self) -> &ElmBase {
        &self.sw.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.sw.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::LogicInput
    }
    fn dump_type(&self) -> u32 {
        b'L' as u32
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {}",
            self.sw.position,
            self.sw.momentary,
            crate::dump::fmt_f64(self.hi_v),
            crate::dump::fmt_f64(self.lo_v)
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
        self.sw.b.volts[0]
    }
    fn get_current_into_node(&self, _n: usize) -> f64 {
        self.sw.b.current
    }
    fn set_current(&mut self, _vn: usize, c: f64) {
        self.sw.b.current = c;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let mut v = if self.sw.position == 0 {
            self.lo_v
        } else {
            self.hi_v
        };
        if self.is_ternary() {
            v = self.sw.position as f64 * 2.5;
        }
        let (n0, vs) = (self.sw.b.nodes[0], self.sw.b.volt_source);
        cx.stamp_voltage_source(0, n0, vs, v);
    }

    fn set_points(&mut self) {
        self.sw.set_points();
        let (p1, p2) = (self.sw.b.point1, self.sw.b.point2);
        self.sw.b.lead1 = interp_point(p1, p2, 1.0 - 12.0 / self.sw.b.dn);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let sz = 20.0; // Java bold 20pt font
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.white_color()
        });
        let s = if self.is_numeric() {
            format!("{}", self.sw.position)
        } else if self.sw.position == 0 {
            "L".to_string()
        } else {
            "H".to_string()
        };
        let w = g.g.text_width(&s, sz);
        let (p1, l1) = (self.sw.b.point1, self.sw.b.lead1);
        self.sw.b.set_bbox_w(p1, l1, 0.0);
        g.g.text(&s, self.sw.b.x2 as f64 - w / 2.0, self.sw.b.y2 as f64 + sz * 0.35, sz);
        self.set_voltage_color(g, self.sw.b.volts[0]);
        draw_thick_line(g, p1, l1);
        self.update_dot_count(g);
        let cc = self.sw.b.cur_count;
        self.draw_dots(g, p1, l1, -cc);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("logic input".to_string());
        let s = if self.is_numeric() {
            format!("{}", self.sw.position)
        } else if self.sw.position == 0 {
            "low".to_string()
        } else {
            "high".to_string()
        };
        arr.push(format!("{} ({})", s, get_voltage_text(self.sw.b.volts[0])));
        arr.push(format!("I = {}", get_current_text(self.get_current())));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::checkbox("Momentary Switch", self.sw.momentary)),
            1 => Some(EditInfo::value("High Voltage", self.hi_v)),
            2 => Some(EditInfo::value("Low Voltage", self.lo_v)),
            3 => Some(EditInfo::checkbox("Numeric", self.is_numeric())),
            4 => Some(EditInfo::checkbox("Ternary", self.is_ternary())),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Bool(b) = v {
                    self.sw.momentary = *b;
                }
            }
            1 => {
                if let EditValue::Num(x) = v {
                    self.hi_v = *x;
                }
            }
            2 => {
                if let EditValue::Num(x) = v {
                    self.lo_v = *x;
                }
            }
            3 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.sw.b.flags |= FLAG_NUMERIC;
                    } else {
                        self.sw.b.flags &= !FLAG_NUMERIC;
                    }
                }
            }
            4 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.sw.b.flags |= FLAG_TERNARY;
                    } else {
                        self.sw.b.flags &= !FLAG_TERNARY;
                    }
                    self.sw.pos_count = if self.is_ternary() { 3 } else { 2 };
                }
            }
            _ => {}
        }
        false
    }
}
