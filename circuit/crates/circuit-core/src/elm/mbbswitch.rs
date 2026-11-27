//! MBBSwitchElm, port of MBBSwitchElm.java (make-before-break SPDT switch).

use super::switch_elm::SwitchElm;
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point_off, Pt};

const OPEN_HS: f64 = 16.0;

pub struct MBBSwitchElm {
    pub sw: SwitchElm,
    pub link: i32,
    volt_sources: [usize; 2],
    pub currents: [f64; 2],
    curcounts: [f64; 3],
    both: bool,
    swposts: [Pt; 2],
    swpoles: [Pt; 2],
}

impl MBBSwitchElm {
    fn setup(b: &mut ElmBase) {
        b.no_diagonal = true;
        b.alloc_nodes(3);
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut sw = SwitchElm::new(x, y);
        MBBSwitchElm::setup(&mut sw.b);
        MBBSwitchElm {
            sw,
            link: 0,
            volt_sources: [0, 0],
            currents: [0.0, 0.0],
            curcounts: [0.0; 3],
            both: false,
            swposts: [Pt::new(0, 0); 2],
            swpoles: [Pt::new(0, 0); 2],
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
        let mut sw = SwitchElm::from_dump(x, y, x2, y2, f, toks);
        let link = toks.next_i32().unwrap_or(0);
        MBBSwitchElm::setup(&mut sw.b);
        let mut e = MBBSwitchElm {
            sw,
            link,
            volt_sources: [0, 0],
            currents: [0.0, 0.0],
            curcounts: [0.0; 3],
            both: false,
            swposts: [Pt::new(0, 0); 2],
            swpoles: [Pt::new(0, 0); 2],
        };
        e.set_points();
        e
    }

    pub fn toggle(&mut self) {
        self.sw.toggle();
        // TODO: Java also syncs position of linked switches (same link id)
        // across the whole element list; that needs sim-level access.
    }
}

impl CircuitElm for MBBSwitchElm {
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
        ElmKind::MbbSwitch
    }
    fn dump_type(&self) -> u32 {
        416
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", self.sw.dump_extra(), self.link)
    }

    fn post_count(&self) -> usize {
        3
    }
    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.sw.b.point1
        } else {
            self.swposts[n - 1]
        }
    }

    fn set_points(&mut self) {
        self.sw.b.set_points_inner();
        self.sw.b.calc_leads(32.0);
        let (p1, p2) = (self.sw.b.point1, self.sw.b.point2);
        let (l1, l2) = (self.sw.b.lead1, self.sw.b.lead2);
        for i in 0..2 {
            let mut hs = -(OPEN_HS as i32) * (i as i32 - (2 - 1) / 2);
            if i == 0 {
                hs = OPEN_HS as i32;
            }
            self.swpoles[i] = interp_point_off(l1, l2, 1.0, hs as f64);
            self.swposts[i] = interp_point_off(p1, p2, 1.0, hs as f64);
        }
        // 4 positions (pole 1, both, pole 2, both)
        self.sw.pos_count = 4;
    }

    fn calculate_current(&mut self) {
        // make sure current of unconnected pole is zero
        if !self.both {
            let pos = self.sw.position as usize;
            self.currents[1 - (pos / 2)] = 0.0;
        }
    }

    fn voltage_source_count(&self) -> usize {
        // Java computes `both` as a side effect here; we recompute it in stamp()
        let pos = self.sw.position;
        if pos == 1 || pos == 3 {
            2
        } else {
            1
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let pos = self.sw.position;
        self.both = pos == 1 || pos == 3;
        let mut vs = 0usize;
        let n0 = self.sw.b.nodes[0];
        if self.both || pos == 0 {
            cx.stamp_voltage_source(n0, self.sw.b.nodes[1], self.volt_sources[vs], 0.0);
            vs += 1;
        }
        if self.both || pos == 2 {
            cx.stamp_voltage_source(n0, self.sw.b.nodes[2], self.volt_sources[vs], 0.0);
        }
    }

    fn set_voltage_source(&mut self, n: usize, v: usize) {
        self.volt_sources[n] = v;
    }

    fn set_current(&mut self, vn: usize, c: f64) {
        if vn == self.volt_sources[0] {
            let pos = self.sw.position as usize;
            self.currents[if self.both { 0 } else { pos / 2 }] = c;
        } else if vn == self.volt_sources[1] {
            self.currents[1] = c;
        }
    }

    fn get_current(&self) -> f64 {
        self.currents[0] + self.currents[1]
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            -self.currents[0] - self.currents[1]
        } else {
            self.currents[n - 1]
        }
    }

    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        if self.both {
            return true;
        }
        let p = 1 + self.sw.position as usize / 2;
        (n1 == 0 && n2 == p) || (n2 == 0 && n1 == p)
    }

    fn is_wire(&self) -> bool {
        true
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.sw.b.point1, self.sw.b.point2);
        self.sw.b.set_bbox_w(p1, p2, OPEN_HS);
        let (sp0, sp1) = (self.swposts[0], self.swposts[1]);
        self.sw.b.adjust_bbox(sp0.x, sp0.y, sp1.x, sp1.y);

        // draw first lead
        self.set_voltage_color(g, self.sw.b.volts[0]);
        draw_thick_line(g, p1, self.sw.b.lead1);

        // draw other leads
        for i in 0..2 {
            self.set_voltage_color(g, self.sw.b.volts[i + 1]);
            draw_thick_line(g, self.swpoles[i], self.swposts[i]);
        }

        // draw switch arm
        if !self.needs_highlight() {
            g.g.set_color(g.white_color());
        }
        let pos = self.sw.position;
        if self.both || pos == 0 {
            draw_thick_line(g, self.sw.b.lead1, self.swpoles[0]);
        }
        if self.both || pos == 2 {
            draw_thick_line(g, self.sw.b.lead1, self.swpoles[1]);
        }

        // draw current
        for i in 0..2 {
            self.curcounts[i] = self.update_dot_count_cur(g, self.currents[i], self.curcounts[i]);
            let (pole, post) = (self.swpoles[i], self.swposts[i]);
            let cc = self.curcounts[i];
            self.draw_dots(g, pole, post, cc);
        }
        self.curcounts[2] =
            self.update_dot_count_cur(g, self.currents[0] + self.currents[1], self.curcounts[2]);
        let cc = self.curcounts[2];
        let l1 = self.sw.b.lead1;
        self.draw_dots(g, p1, l1, cc);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(format!(
            "switch ({}PDT, MBB)",
            if self.link == 0 { "S" } else { "D" }
        ));
        arr.push(format!(
            "I = {}",
            crate::unitfmt::get_current_d_text(self.get_current())
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 1 {
            Some(EditInfo::value("Switch Group", self.link as f64))
        } else {
            self.sw.get_edit_info(n)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 1 {
            if let EditValue::Num(x) = v {
                self.link = *x as i32;
            }
            false
        } else {
            self.sw.set_edit_value(n, v)
        }
    }
}
