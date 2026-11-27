//! PotElm, port of PotElm.java (3-terminal potentiometer).

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point, interp_point2, interp_point_off, sign, Pt};
use crate::unitfmt::{get_current_d_text, get_short_unit_text, get_unit_text, get_voltage_d_text};

pub const FLAG_SHOW_VALUES: u32 = 1;

pub struct PotElm {
    pub b: ElmBase,
    pub position: f64,
    pub max_resistance: f64,
    pub resistance1: f64,
    pub resistance2: f64,
    pub current1: f64,
    pub current2: f64,
    pub current3: f64,
    curcount1: f64,
    curcount2: f64,
    curcount3: f64,
    pub slider_text: String,
    post3: Pt,
    corner2: Pt,
    arrow_point: Pt,
    midpoint: Pt,
    arrow1: Pt,
    arrow2: Pt,
}

// Java uses sim.gridSize; default grid is 16.
const GRID_SIZE: i32 = 16;

impl PotElm {
    pub fn new(x: i32, y: i32) -> Self {
        PotElm {
            b: ElmBase::new(x, y, FLAG_SHOW_VALUES, 3),
            position: 0.5,
            max_resistance: 1000.0,
            resistance1: 0.0,
            resistance2: 0.0,
            current1: 0.0,
            current2: 0.0,
            current3: 0.0,
            curcount1: 0.0,
            curcount2: 0.0,
            curcount3: 0.0,
            slider_text: "Resistance".to_string(),
            post3: Pt::new(0, 0),
            corner2: Pt::new(0, 0),
            arrow_point: Pt::new(0, 0),
            midpoint: Pt::new(0, 0),
            arrow1: Pt::new(0, 0),
            arrow2: Pt::new(0, 0),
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
        let mut e = PotElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 3);
        e.max_resistance = toks.next_f64().unwrap_or(1000.0);
        e.position = toks.next_f64().unwrap_or(0.5);
        let text = toks.rest_joined();
        e.slider_text = if text.is_empty() {
            "Resistance".to_string()
        } else {
            text
        };
        e
    }
}

impl CircuitElm for PotElm {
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
        ElmKind::Pot
    }
    fn dump_type(&self) -> u32 {
        174
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {}",
            fmt_f64(self.max_resistance),
            fmt_f64(self.position),
            self.slider_text
        )
    }

    fn post_count(&self) -> usize {
        3
    }
    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 1 {
            self.b.point2
        } else {
            self.post3
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let gs = GRID_SIZE;
        let (dx, dy) = (self.b.dx, self.b.dy);
        let mut offset: i32;
        if dx.abs() > dy.abs() {
            let my_len = 2 * gs * sign(dx) * ((dx.abs() + 2 * gs - 1) / (2 * gs));
            self.b.point2 = Pt::new(self.b.point1.x + my_len, self.b.point1.y);
            offset = if dx < 0 { dy } else { -dy };
        } else {
            let my_len = 2 * gs * sign(dy) * ((dy.abs() + 2 * gs - 1) / (2 * gs));
            if dy != 0 {
                self.b.point2 = Pt::new(self.b.point1.x, self.b.point1.y + my_len);
                offset = if dy > 0 { dx } else { -dx };
            } else {
                offset = 0;
            }
        }
        if offset == 0 {
            offset = gs;
        }
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.dn = distance(p1, p2);
        let body_len = 32.0;
        self.b.calc_leads(body_len);
        let dn = self.b.dn;
        let soff = ((self.position - 0.5) * body_len) as i32;
        self.post3 = interp_point_off(p1, p2, 0.5, -offset as f64);
        self.corner2 = interp_point_off(p1, p2, soff as f64 / dn + 0.5, -offset as f64);
        self.arrow_point =
            interp_point_off(p1, p2, soff as f64 / dn + 0.5, -8.0 * sign(offset) as f64);
        self.midpoint = interp_point(p1, p2, soff as f64 / dn + 0.5);
        let clen = (offset.abs() - 8) as f64;
        let cf = if clen != 0.0 { (clen - 8.0) / clen } else { 0.0 };
        (self.arrow1, self.arrow2) = interp_point2(self.corner2, self.arrow_point, cf, 8.0);
    }

    fn reset(&mut self) {
        self.curcount1 = 0.0;
        self.curcount2 = 0.0;
        self.curcount3 = 0.0;
        let n = self.post_count() + self.internal_node_count();
        for i in 0..self.b.volts.len().min(n) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
    }

    fn calculate_current(&mut self) {
        if self.resistance1 == 0.0 {
            return; // avoid NaN
        }
        self.current1 = (self.b.volts[0] - self.b.volts[2]) / self.resistance1;
        self.current2 = (self.b.volts[1] - self.b.volts[2]) / self.resistance2;
        self.current3 = -self.current1 - self.current2;
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            -self.current1
        } else if n == 1 {
            -self.current2
        } else {
            -self.current3
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.resistance1 = self.max_resistance * self.position;
        self.resistance2 = self.max_resistance * (1.0 - self.position);
        let (n0, n1, n2) = (self.b.nodes[0], self.b.nodes[1], self.b.nodes[2]);
        cx.stamp_resistor(n0, n2, self.resistance1);
        cx.stamp_resistor(n2, n1, self.resistance2);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let segments = 16usize;
        let hs = if g.euro_resistor { 6.0 } else { 8.0 };
        let (v1, v2, v3) = (self.b.volts[0], self.b.volts[1], self.b.volts[2]);
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        self.draw_2_leads(g);
        self.set_power_color(g);
        let segf = 1.0 / segments as f64;
        let divide = (segments as f64 * self.position) as usize;
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let seg_v = |i: usize| -> f64 {
            if i < divide {
                v1 + (v3 - v1) * i as f64 / divide.max(1) as f64
            } else {
                v3 + (v2 - v3) * (i - divide) as f64 / (segments - divide).max(1) as f64
            }
        };
        if !g.euro_resistor {
            // draw zigzag
            let mut ox = 0i32;
            for i in 0..segments {
                let nx = match i & 3 {
                    0 => 1,
                    2 => -1,
                    _ => 0,
                };
                self.set_voltage_color(g, seg_v(i));
                let ps1 = interp_point_off(l1, l2, i as f64 * segf, -hs * ox as f64);
                let ps2 = interp_point_off(l1, l2, (i + 1) as f64 * segf, -hs * nx as f64);
                draw_thick_line(g, ps1, ps2);
                ox = nx;
            }
        } else {
            // draw rectangle
            self.set_voltage_color(g, v1);
            let (ps1, ps2) = interp_point2(l1, l2, 0.0, hs);
            draw_thick_line(g, ps1, ps2);
            for i in 0..segments {
                self.set_voltage_color(g, seg_v(i));
                let (ps1, ps2) = interp_point2(l1, l2, i as f64 * segf, hs);
                let (ps3, ps4) = interp_point2(l1, l2, (i + 1) as f64 * segf, hs);
                draw_thick_line(g, ps1, ps3);
                draw_thick_line(g, ps2, ps4);
            }
            let (ps1, ps2) = interp_point2(l1, l2, 1.0, hs);
            draw_thick_line(g, ps1, ps2);
        }
        // wiper
        self.set_voltage_color(g, v3);
        draw_thick_line(g, self.post3, self.corner2);
        draw_thick_line(g, self.corner2, self.arrow_point);
        draw_thick_line(g, self.arrow1, self.arrow_point);
        draw_thick_line(g, self.arrow2, self.arrow_point);
        // current dots
        self.curcount1 = self.update_dot_count_cur(g, self.current1, self.curcount1);
        self.curcount2 = self.update_dot_count_cur(g, self.current2, self.curcount2);
        self.curcount3 = self.update_dot_count_cur(g, self.current3, self.curcount3);
        if !g.drag_elm_active {
            let (cc1, cc2, cc3) = (self.curcount1, self.curcount2, self.curcount3);
            let (mid, corner, post3) = (self.midpoint, self.corner2, self.post3);
            self.draw_dots(g, p1, mid, cc1);
            self.draw_dots(g, p2, mid, cc2);
            self.draw_dots(g, post3, corner, cc3);
            self.draw_dots(g, corner, mid, cc3 + distance(post3, corner));
        }
        self.draw_posts(g);

        if g.show_values && self.resistance1 > 0.0 && self.b.flags & FLAG_SHOW_VALUES != 0 {
            // check for vertical pot with 3rd terminal on left
            let reverse_y = self.post3.x < l1.x && l1.x == l2.x;
            // check for horizontal pot with 3rd terminal on top
            let reverse_x = self.post3.y < l1.y && l1.x != l2.x;
            // check if we need to swap texts (if leads are reversed)
            let rev = (l1.x == l2.x && l1.y < l2.y) || (l1.y == l2.y && l1.x > l2.x);
            let s1 = get_short_unit_text(if rev { self.resistance2 } else { self.resistance1 }, "");
            let s2 = get_short_unit_text(if rev { self.resistance1 } else { self.resistance2 }, "");
            g.g.set_color(g.white_color());
            let sz = g.font_size;
            let ya = (sz / 2.0) as i32;
            let (a1, a2, ap) = (self.arrow1, self.arrow2, self.arrow_point);
            if l1.x == l2.x {
                let w = g.g.text_width(&s1, sz) as i32;
                let xx = if !reverse_y { ap.x + 2 } else { ap.x - 2 - w };
                g.g.text(&s1, xx as f64, a1.y.max(a2.y) as f64 + 5.0 + ya as f64, sz);
                let w2 = g.g.text_width(&s2, sz) as i32;
                let xx = if !reverse_y { ap.x + 2 } else { ap.x - 2 - w2 };
                g.g.text(&s2, xx as f64, a1.y.min(a2.y) as f64 - 3.0, sz);
            } else {
                let w = g.g.text_width(&s1, sz) as i32;
                let yy = if !reverse_x { ap.y as f64 + 4.0 + ya as f64 } else { ap.y as f64 - 4.0 };
                g.g.text(&s1, (a1.x.min(a2.x) - 2 - w) as f64, yy, sz);
                let yy = if !reverse_x { ap.y as f64 + 4.0 + ya as f64 } else { ap.y as f64 - 4.0 };
                g.g.text(&s2, (a1.x.max(a2.x) + 2) as f64, yy, sz);
            }
        }
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("potentiometer".to_string());
        arr.push(format!("Vd = {}", get_voltage_d_text(self.get_voltage_diff())));
        arr.push(format!("R1 = {}", get_unit_text(self.resistance1, "\u{03a9}")));
        arr.push(format!("R2 = {}", get_unit_text(self.resistance2, "\u{03a9}")));
        arr.push(format!("I1 = {}", get_current_d_text(self.current1)));
        arr.push(format!("I2 = {}", get_current_d_text(self.current2)));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Resistance (ohms)", self.max_resistance)),
            1 => Some(EditInfo::text("Slider Text", self.slider_text.clone())),
            2 => Some(EditInfo::checkbox(
                "Show Values",
                self.b.flags & FLAG_SHOW_VALUES != 0,
            )),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.max_resistance = *x;
                }
            }
            1 => {
                if let EditValue::Text(t) = v {
                    self.slider_text = t.clone();
                }
            }
            2 => {
                if let EditValue::Bool(on) = v {
                    if *on {
                        self.b.flags |= FLAG_SHOW_VALUES;
                    } else {
                        self.b.flags &= !FLAG_SHOW_VALUES;
                    }
                }
            }
            _ => {}
        }
        false
    }
}
