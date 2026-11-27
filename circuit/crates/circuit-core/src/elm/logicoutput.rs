//! LogicOutputElm, port of LogicOutputElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::interp_point;
use crate::unitfmt::get_voltage_text;

pub const FLAG_TERNARY: u32 = 1;
pub const FLAG_NUMERIC: u32 = 2;
pub const FLAG_PULLDOWN: u32 = 4;

pub struct LogicOutputElm {
    pub b: ElmBase,
    pub threshold: f64,
    value: String, // last displayed value (Java field set in draw)
}

impl LogicOutputElm {
    pub fn new(x: i32, y: i32) -> Self {
        LogicOutputElm {
            b: ElmBase::new(x, y, 0, 1),
            threshold: 2.5,
            value: String::new(),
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
        LogicOutputElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            threshold: toks.next_f64().unwrap_or(2.5),
            value: String::new(),
        }
    }

    pub fn is_ternary(&self) -> bool {
        self.b.flags & FLAG_TERNARY != 0
    }
    pub fn is_numeric(&self) -> bool {
        self.b.flags & (FLAG_TERNARY | FLAG_NUMERIC) != 0
    }
    pub fn needs_pull_down(&self) -> bool {
        self.b.flags & FLAG_PULLDOWN != 0
    }
}

impl CircuitElm for LogicOutputElm {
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
        ElmKind::LogicOutput
    }
    fn dump_type(&self) -> u32 {
        b'M' as u32
    }
    fn dump_extra(&self) -> String {
        crate::dump::fmt_f64(self.threshold)
    }

    fn post_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }

    fn stamp(&mut self, cx: &mut Cx) {
        if self.needs_pull_down() {
            cx.stamp_resistor(self.b.nodes[0], 0, 1e6);
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.lead1 = interp_point(p1, p2, 1.0 - 12.0 / self.b.dn);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let sz = 20.0; // Java bold 20pt font
        // Java: always lightGrayColor (highlight color is commented out)
        g.g.set_color(g.light_gray_color());
        let v0 = self.b.volts[0];
        let s = if self.is_ternary() {
            if v0 > 3.75 {
                "2"
            } else if v0 > 1.25 {
                "1"
            } else {
                "0"
            }
        } else if self.is_numeric() {
            if v0 < self.threshold {
                "0"
            } else {
                "1"
            }
        } else if v0 < self.threshold {
            "L"
        } else {
            "H"
        };
        self.value = s.to_string();
        let w = g.g.text_width(s, sz);
        let (p1, l1) = (self.b.point1, self.b.lead1);
        self.b.set_bbox_w(p1, l1, 0.0);
        g.g.text(s, self.b.x2 as f64 - w / 2.0, self.b.y2 as f64 + sz * 0.35, sz);
        self.set_voltage_color(g, v0);
        draw_thick_line(g, p1, l1);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("logic output".to_string());
        let s = if self.is_numeric() {
            self.value.clone()
        } else if self.b.volts[0] < self.threshold {
            "low".to_string()
        } else {
            "high".to_string()
        };
        arr.push(s);
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Threshold", self.threshold)),
            1 => Some(EditInfo::checkbox("Current Required", self.needs_pull_down())),
            2 => Some(EditInfo::checkbox("Numeric", self.is_numeric())),
            3 => Some(EditInfo::checkbox("Ternary", self.is_ternary())),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.threshold = *x;
                }
            }
            1 => {
                if let EditValue::Bool(b) = v {
                    // Java parity: `flags = FLAG_PULLDOWN` (assignment, clears other flags)
                    if *b {
                        self.b.flags = FLAG_PULLDOWN;
                    } else {
                        self.b.flags &= !FLAG_PULLDOWN;
                    }
                }
            }
            2 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.b.flags |= FLAG_NUMERIC;
                    } else {
                        self.b.flags &= !FLAG_NUMERIC;
                    }
                }
            }
            3 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.b.flags |= FLAG_TERNARY;
                    } else {
                        self.b.flags &= !FLAG_TERNARY;
                    }
                }
            }
            _ => {}
        }
        false
    }
}
