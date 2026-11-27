//! SwitchElm / Switch2Elm / PushSwitchElm, port of SwitchElm.java, Switch2Elm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point_off, Pt};

pub const OPEN_HS: i32 = 16;

// SPST switch. position 0 == closed, position 1 == open
pub struct SwitchElm {
    pub b: ElmBase,
    pub momentary: bool,
    pub position: i32,
    pub pos_count: i32,
    ps: Pt,
    ps2: Pt,
}

impl SwitchElm {
    pub fn new(x: i32, y: i32) -> Self {
        SwitchElm::with_momentary(x, y, false)
    }
    pub fn with_momentary(x: i32, y: i32, momentary: bool) -> Self {
        SwitchElm {
            b: ElmBase::new(x, y, 0, 2),
            momentary,
            position: if momentary { 1 } else { 0 },
            pos_count: 2,
            ps: Pt::new(0, 0),
            ps2: Pt::new(0, 0),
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
        let mut e = SwitchElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        if let Some(str_pos) = toks.next_str() {
            e.position = match str_pos {
                "true" => 1,
                "false" => 0,
                _ => str_pos.parse::<i32>().unwrap_or(0),
            };
        }
        e.momentary = toks.next_str() == Some("true");
        e.pos_count = 2;
        e.set_points();
        e
    }

    pub fn toggle(&mut self) {
        self.position += 1;
        if self.position >= self.pos_count {
            self.position = 0;
        }
    }

    fn draw_impl(&mut self, g: &mut DrawCtx) {
        let hs1 = if self.position == 1 { 0 } else { 2 };
        let hs2 = if self.position == 1 { OPEN_HS } else { 2 };
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, OPEN_HS as f64);
        self.draw_2_leads(g);
        if self.position == 0 {
            self.do_dots(g);
        }
        if !self.needs_highlight() {
            g.g.set_color(g.white_color());
        }
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        self.ps = interp_point_off(l1, l2, 0.0, hs1 as f64);
        self.ps2 = interp_point_off(l1, l2, 1.0, hs2 as f64);
        draw_thick_line(g, self.ps, self.ps2);
        self.draw_posts(g);
    }
}

impl CircuitElm for SwitchElm {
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
        ElmKind::Switch
    }
    fn dump_type(&self) -> u32 {
        b's' as u32
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", self.position, self.momentary)
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
    }

    fn calculate_current(&mut self) {
        if self.position == 1 {
            self.b.current = 0.0;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        if self.position == 0 {
            let (n0, n1, vs) = (self.b.nodes[0], self.b.nodes[1], self.b.volt_source);
            cx.stamp_voltage_source(n0, n1, vs, 0.0);
        }
    }
    fn voltage_source_count(&self) -> usize {
        if self.position == 1 {
            0
        } else {
            1
        }
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        self.position == 0
    }
    fn is_wire(&self) -> bool {
        self.position == 0
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.draw_impl(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(if self.momentary {
            "push switch (SPST)".to_string()
        } else {
            "switch (SPST)".to_string()
        });
        if self.position == 1 {
            arr.push("open".to_string());
            arr.push(format!(
                "Vd = {}",
                crate::unitfmt::get_voltage_d_text(self.get_voltage_diff())
            ));
        } else {
            arr.push("closed".to_string());
            arr.push(format!(
                "V = {}",
                crate::unitfmt::get_voltage_text(self.b.volts[0])
            ));
            arr.push(format!(
                "I = {}",
                crate::unitfmt::get_current_d_text(self.get_current())
            ));
        }
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::checkbox("Momentary Switch", self.momentary))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Bool(b) = v {
                self.momentary = *b;
            }
        }
        false
    }
}

// SPDT (or more throws) switch
pub const FLAG_CENTER_OFF: u32 = 1;

pub struct Switch2Elm {
    pub sw: SwitchElm,
    pub link: i32,
    pub throw_count: i32,
    sw_posts: Vec<Pt>,
    sw_poles: Vec<Pt>,
}

impl Switch2Elm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = Switch2Elm::with_momentary(x, y, false);
        e.sw.b.no_diagonal = true;
        e
    }
    pub fn with_momentary(x: i32, y: i32, momentary: bool) -> Self {
        let mut sw = SwitchElm::with_momentary(x, y, momentary);
        sw.b.no_diagonal = true;
        let mut e = Switch2Elm {
            sw,
            link: 0,
            throw_count: 2,
            sw_posts: Vec::new(),
            sw_poles: Vec::new(),
        };
        e.sw.b.alloc_nodes(e.post_count());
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
        let sw = SwitchElm::from_dump(x, y, x2, y2, f, toks);
        let link = toks.next_i32().unwrap_or(0);
        let throw_count = toks.next_i32().unwrap_or(2);
        let mut e = Switch2Elm {
            sw,
            link,
            throw_count,
            sw_posts: Vec::new(),
            sw_poles: Vec::new(),
        };
        e.sw.b.alloc_nodes(e.post_count());
        e.sw.b.no_diagonal = true;
        e.set_points();
        e
    }

    pub fn has_center_off(&self) -> bool {
        self.sw.b.flags & FLAG_CENTER_OFF != 0 && self.throw_count == 2
    }
    pub fn toggle(&mut self) {
        self.sw.toggle();
    }
}

impl CircuitElm for Switch2Elm {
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
        ElmKind::Switch2
    }
    fn dump_type(&self) -> u32 {
        b'S' as u32
    }
    fn dump_extra(&self) -> String {
        format!("{} {} {}", self.sw.dump_extra(), self.link, self.throw_count)
    }

    fn post_count(&self) -> usize {
        1 + self.throw_count as usize
    }
    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.sw.b.point1
        } else {
            self.sw_posts[n - 1]
        }
    }

    fn set_points(&mut self) {
        self.sw.b.set_points_inner();
        self.sw.b.calc_leads(32.0);
        let tc = self.throw_count as usize;
        self.sw_posts = vec![Pt::new(0, 0); tc];
        self.sw_poles = vec![Pt::new(0, 0); tc + 2];
        let (p1, p2) = (self.sw.b.point1, self.sw.b.point2);
        let (l1, l2) = (self.sw.b.lead1, self.sw.b.lead2);
        for i in 0..tc {
            let mut hs = -(OPEN_HS as i32) * (i as i32 - (tc as i32 - 1) / 2);
            if tc == 2 && i == 0 {
                hs = OPEN_HS;
            }
            self.sw_poles[i] = interp_point_off(l1, l2, 1.0, hs as f64);
            self.sw_posts[i] = interp_point_off(p1, p2, 1.0, hs as f64);
        }
        self.sw_poles[tc] = l2; // for center off
        self.sw.pos_count = if self.has_center_off() { 3 } else { tc as i32 };
    }

    fn calculate_current(&mut self) {
        if self.sw.position == 2 && self.has_center_off() {
            self.sw.b.current = 0.0;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        if self.sw.position == 2 && self.has_center_off() {
            return;
        }
        let n0 = self.sw.b.nodes[0];
        let np = self.sw.b.nodes[self.sw.position as usize + 1];
        let vs = self.sw.b.volt_source;
        cx.stamp_voltage_source(n0, np, vs, 0.0);
    }
    fn voltage_source_count(&self) -> usize {
        if self.sw.position == 2 && self.has_center_off() {
            0
        } else {
            1
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        if self.sw.position == 2 && self.has_center_off() {
            return false;
        }
        let p = self.sw.position as usize + 1;
        (n1 == 0 && n2 == p) || (n2 == 0 && n1 == p)
    }
    fn is_wire(&self) -> bool {
        true
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            -self.sw.b.current
        } else if n == self.sw.position as usize + 1 {
            self.sw.b.current
        } else {
            0.0
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.sw.b.point1, self.sw.b.point2);
        self.sw.b.set_bbox_w(p1, p2, OPEN_HS as f64);
        let tc = self.throw_count as usize;
        let (sp0, spn) = (self.sw_posts[0], self.sw_posts[tc - 1]);
        self.sw.b.adjust_bbox(sp0.x, sp0.y, spn.x, spn.y);

        // draw first lead
        self.set_voltage_color(g, self.sw.b.volts[0]);
        draw_thick_line(g, p1, self.sw.b.lead1);
        // draw other leads
        for i in 0..tc {
            self.set_voltage_color(g, self.sw.b.volts[i + 1]);
            draw_thick_line(g, self.sw_poles[i], self.sw_posts[i]);
        }
        // draw switch arm
        if !self.needs_highlight() {
            g.g.set_color(g.white_color());
        }
        let pos = self.sw.position as usize;
        draw_thick_line(g, self.sw.b.lead1, self.sw_poles[pos]);
        self.update_dot_count(g);
        let cc = self.sw.b.cur_count;
        let l1 = self.sw.b.lead1;
        self.draw_dots(g, p1, l1, cc);
        if self.sw.position != 2 {
            let (pole, post) = (self.sw_poles[pos], self.sw_posts[pos]);
            self.draw_dots(g, pole, post, cc);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        let lp = if self.link == 0 { "S" } else { "D" };
        let throws = if self.throw_count > 2 {
            format!("{}T)", self.throw_count)
        } else {
            "DT)".to_string()
        };
        arr.push(format!("switch ({}P{}", lp, throws));
        arr.push(format!(
            "I = {}",
            crate::unitfmt::get_current_d_text(self.get_current())
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => self.sw.get_edit_info(0),
            1 => Some(EditInfo::value("Switch Group", self.link as f64)),
            2 => Some(EditInfo::value("# of Throws", self.throw_count as f64)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => self.sw.set_edit_value(0, v),
            1 => {
                if let EditValue::Num(x) = v {
                    self.link = *x as i32;
                }
                false
            }
            2 => {
                if let EditValue::Num(x) = v {
                    if *x >= 2.0 {
                        self.throw_count = *x as i32;
                    }
                    if self.throw_count > 2 {
                        self.sw.momentary = false;
                    }
                    let n = self.post_count();
                    self.sw.b.alloc_nodes(n);
                    self.set_points();
                }
                false
            }
            _ => false,
        }
    }
}

// push switch: dumps as a momentary SwitchElm
pub struct PushSwitchElm {
    pub sw: SwitchElm,
}

impl PushSwitchElm {
    pub fn new(x: i32, y: i32) -> Self {
        PushSwitchElm {
            sw: SwitchElm::with_momentary(x, y, true),
        }
    }
    pub fn toggle(&mut self) {
        self.sw.toggle();
    }
}

impl CircuitElm for PushSwitchElm {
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
        ElmKind::PushSwitch
    }
    fn dump_type(&self) -> u32 {
        b's' as u32
    }
    fn dump_extra(&self) -> String {
        self.sw.dump_extra()
    }
    fn set_points(&mut self) {
        self.sw.set_points();
    }
    fn calculate_current(&mut self) {
        self.sw.calculate_current();
    }
    fn stamp(&mut self, cx: &mut Cx) {
        self.sw.stamp(cx);
    }
    fn voltage_source_count(&self) -> usize {
        self.sw.voltage_source_count()
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        self.sw.get_connection(n1, n2)
    }
    fn is_wire(&self) -> bool {
        self.sw.is_wire()
    }
    fn draw(&mut self, g: &mut DrawCtx) {
        self.sw.draw_impl(g);
    }
    fn get_info(&self, arr: &mut Vec<String>) {
        self.sw.get_info(arr);
    }
    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.sw.get_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.sw.set_edit_value(n, v)
    }
}
