//! OutputElm, port of OutputElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::{get_unit_text_with_scale, get_voltage_text};

pub const FLAG_VALUE: u32 = 1;

pub struct OutputElm {
    pub b: ElmBase,
    pub scale: i32,
}

impl OutputElm {
    pub fn new(x: i32, y: i32) -> Self {
        OutputElm {
            b: ElmBase::new(x, y, 0, 1),
            scale: 0,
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
        let mut e = OutputElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            scale: 0,
        };
        if let Some(s) = toks.next_i32() {
            e.scale = s;
        }
        e
    }
}

impl CircuitElm for OutputElm {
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
        ElmKind::Output
    }
    fn dump_type(&self) -> u32 {
        b'O' as u32
    }
    fn dump_extra(&self) -> String {
        format!("{}", self.scale)
    }

    fn post_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }
    fn get_current_into_node(&self, _n: usize) -> f64 {
        0.0
    }

    fn reset(&mut self) {
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.lead1 = Pt::new(0, 0);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let selected = self.needs_highlight();
        let sz = 14.0;
        g.g.set_color(if selected { Color::CYAN } else { g.white_color() });
        let s = if self.b.flags & FLAG_VALUE != 0 {
            get_unit_text_with_scale(self.b.volts[0], "V", self.scale)
        } else {
            "out".to_string()
        };
        let w = g.g.text_width(&s, sz);
        self.b.lead1 =
            interp_point(self.b.point1, self.b.point2, 1.0 - (w / 2.0 + 8.0) / self.b.dn);
        let (p1, l1) = (self.b.point1, self.b.lead1);
        self.b.set_bbox_w(p1, l1, 0.0);
        // centered text at x2, y2
        g.g.text(
            &s,
            self.b.x2 as f64 - w / 2.0,
            self.b.y2 as f64 + sz * 0.35,
            sz,
        );
        self.set_voltage_color(g, self.b.volts[0]);
        if selected {
            g.g.set_color(Color::CYAN);
        }
        draw_thick_line(g, p1, l1);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("output".to_string());
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::checkbox(
                "Show Voltage",
                self.b.flags & FLAG_VALUE != 0,
            ))
        } else if n == 1 {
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
                    self.b.flags |= FLAG_VALUE;
                } else {
                    self.b.flags &= !FLAG_VALUE;
                }
            }
        } else if n == 1 {
            if let EditValue::Choice(i) = v {
                self.scale = *i as i32;
            }
        }
        false
    }
}
