//! GroundElm, port of GroundElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::interp_point;
use crate::unitfmt::get_current_text;

pub struct GroundElm {
    pub b: ElmBase,
    pub symbol_type: i32,
}

impl GroundElm {
    pub fn new(x: i32, y: i32, symbol_type: i32) -> Self {
        GroundElm {
            b: ElmBase::new(x, y, 0, 1),
            symbol_type,
        }
    }
    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut crate::dump::Toks) -> Self {
        let mut symbol_type = 0;
        if toks.has_more() {
            if let Some(v) = toks.next_i32() {
                symbol_type = v;
            }
        }
        GroundElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            symbol_type,
        }
    }
}

impl CircuitElm for GroundElm {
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
        ElmKind::Ground
    }
    fn dump_type(&self) -> u32 {
        b'g' as u32
    }
    fn dump_extra(&self) -> String {
        format!("{}", self.symbol_type)
    }
    fn post_count(&self) -> usize {
        1
    }
    fn set_current(&mut self, _vn: usize, c: f64) {
        self.b.current = -c;
    }
    fn stamp(&mut self, cx: &mut Cx) {
        let n0 = self.b.nodes[0];
        let vs = self.b.volt_source;
        cx.stamp_voltage_source(0, n0, vs, 0.0);
    }
    fn get_voltage_diff(&self) -> f64 {
        0.0
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        true
    }
    fn get_current_into_node(&self, _n: usize) -> f64 {
        -self.b.current
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let b = &self.b;
        let (p1, p2) = (b.point1, b.point2);
        let (dn, dpx1, dpy1, dx, dy) = (b.dn, b.dpx1, b.dpy1, b.dx, b.dy);
        self.set_voltage_color(g, 0.0);
        draw_thick_line(g, p1, p2);
        if self.symbol_type == 0 {
            for i in 0..3 {
                let a = 10 - i * 4;
                let boff = i * 5;
                let (ps1, ps2) =
                    crate::geom::interp_point2(p1, p2, 1.0 + boff as f64 / dn, a as f64);
                draw_thick_line(g, ps1, ps2);
            }
        } else if self.symbol_type == 1 {
            let (ps1, ps2) = crate::geom::interp_point2(p1, p2, 1.0, 10.0);
            draw_thick_line(g, ps1, ps2);
            for i in 0..=2 {
                let p = interp_point(ps1, ps2, i as f64 / 2.0);
                let qx = (p.x as f64 - 5.0 * dpx1 + 8.0 * dx as f64 / dn) as i32;
                let qy = (p.y as f64 + 8.0 * dy as f64 / dn - 5.0 * dpy1) as i32;
                draw_thick_line(g, p, crate::geom::Pt::new(qx, qy));
            }
        } else if self.symbol_type == 2 {
            let (ps1, ps2) = crate::geom::interp_point2(p1, p2, 1.0, 10.0);
            draw_thick_line(g, ps1, ps2);
            let ps3x = (p2.x as f64 + 10.0 * dx as f64 / dn) as i32;
            let ps3y = (p2.y as f64 + 10.0 * dy as f64 / dn) as i32;
            draw_thick_line(g, ps1, crate::geom::Pt::new(ps3x, ps3y));
            draw_thick_line(g, ps2, crate::geom::Pt::new(ps3x, ps3y));
        } else {
            let (ps1, ps2) = crate::geom::interp_point2(p1, p2, 1.0, 10.0);
            draw_thick_line(g, ps1, ps2);
        }
        let ps2 = interp_point(p1, p2, 1.0 + 11.0 / dn);
        self.update_dot_count(g);
        self.draw_dots(g, p1, ps2, self.b.cur_count);
        self.b.set_bbox_w(p1, ps2, 11.0);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("ground".to_string());
        arr.push(format!("I = {}", get_current_text(self.get_current())));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::choice(
                "Symbol",
                vec![
                    "Earth".to_string(),
                    "Chassis".to_string(),
                    "Signal".to_string(),
                    "Common".to_string(),
                ],
                self.symbol_type as usize,
            ))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Choice(i) = v {
                self.symbol_type = *i as i32;
            }
        }
        false
    }
}
