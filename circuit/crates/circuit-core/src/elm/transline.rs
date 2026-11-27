//! TransLineElm, port of TransLineElm.java (transmission line with delay buffer).

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point_off, sign, Grid, Pt};
use crate::unitfmt::get_unit_text;

// Java uses sim.maxTimeStep for new elements and reset(); use the Cx default here.
const DEFAULT_TIME_STEP: f64 = 5e-6;
// Java sim.gridSize / 2
const SEP: f64 = 8.0;

pub struct TransLineElm {
    pub b: ElmBase, // 4 posts + 2 internal nodes
    pub delay: f64,
    pub imped: f64,
    pub width: i32,
    voltage_l: Vec<f64>,
    voltage_r: Vec<f64>,
    len_steps: usize,
    ptr: usize,
    last_step_t: f64,
    volt_source1: usize,
    volt_source2: usize,
    pub current1: f64,
    pub current2: f64,
    cur_count1: f64,
    cur_count2: f64,
    posts: [Pt; 4],
    inner: [Pt; 4],
}

impl TransLineElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut b = ElmBase::new(x, y, 0, 6);
        b.no_diagonal = true;
        TransLineElm {
            b,
            delay: 1000.0 * DEFAULT_TIME_STEP,
            imped: 75.0,
            width: 0,
            voltage_l: Vec::new(),
            voltage_r: Vec::new(),
            len_steps: 0,
            ptr: 0,
            last_step_t: -1.0,
            volt_source1: 0,
            volt_source2: 0,
            current1: 0.0,
            current2: 0.0,
            cur_count1: 0.0,
            cur_count2: 0.0,
            posts: [Pt::new(0, 0); 4],
            inner: [Pt::new(0, 0); 4],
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
        let mut e = TransLineElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 6);
        e.b.no_diagonal = true;
        e.delay = toks.next_f64().unwrap_or(1000.0 * DEFAULT_TIME_STEP);
        e.imped = toks.next_f64().unwrap_or(75.0);
        e.width = toks.next_i32().unwrap_or(16);
        // next slot is for resistance (losses), which is not implemented
        toks.next_f64();
        e.set_points();
        e
    }

    // Java reset() allocates the delay buffers from sim.maxTimeStep; here we do
    // it at stamp time when the time step is known.
    fn setup_buffers(&mut self, time_step: f64) {
        if time_step <= 0.0 {
            return;
        }
        self.len_steps = (self.delay / time_step) as usize;
        if self.len_steps > 100000 {
            self.voltage_l = Vec::new();
            self.voltage_r = Vec::new();
        } else if self.voltage_l.len() != self.len_steps {
            self.voltage_l = vec![0.0; self.len_steps];
            self.voltage_r = vec![0.0; self.len_steps];
        } else {
            self.voltage_l.fill(0.0);
            self.voltage_r.fill(0.0);
        }
        self.ptr = 0;
        self.last_step_t = -1.0;
    }
}

impl CircuitElm for TransLineElm {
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
        ElmKind::TransLine
    }
    fn dump_type(&self) -> u32 {
        171
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {}",
            fmt_f64(self.delay),
            fmt_f64(self.imped),
            self.width,
            fmt_f64(0.0)
        )
    }

    fn post_count(&self) -> usize {
        4
    }
    fn internal_node_count(&self) -> usize {
        2
    }
    fn voltage_source_count(&self) -> usize {
        2
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        if n == 0 {
            self.volt_source1 = v;
        } else {
            self.volt_source2 = v;
        }
    }
    fn set_current(&mut self, vn: usize, c: f64) {
        if vn == self.volt_source1 {
            self.current1 = c;
        } else {
            self.current2 = c;
        }
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn get_post(&self, n: usize) -> Pt {
        self.posts[n]
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        match n {
            0 => self.current1,
            2 => -self.current1,
            3 => -self.current2,
            _ => self.current2,
        }
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        let mut xx = grid.snap(xx);
        let mut yy = grid.snap(yy);
        let (x, y) = (self.b.x, self.b.y);
        let w1 = grid.size.max((yy - y).abs());
        let w2 = grid.size.max((xx - x).abs());
        if w1 > w2 {
            xx = x;
            self.width = w2;
        } else {
            yy = y;
            self.width = w1;
        }
        let b = self.base_mut();
        b.x2 = xx;
        b.y2 = yy;
        self.set_points();
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let ds = if self.b.dy == 0 {
            sign(self.b.dx)
        } else {
            -sign(self.b.dy)
        };
        let (p1, p2) = (self.b.point1, self.b.point2);
        let w = self.width as f64;
        let p3 = interp_point_off(p1, p2, 0.0, w * ds as f64);
        let p4 = interp_point_off(p1, p2, 1.0, w * ds as f64);
        let p5 = interp_point_off(p1, p2, 0.0, (w / 2.0 - SEP) * ds as f64);
        let p6 = interp_point_off(p1, p2, 1.0, (w / 2.0 - SEP) * ds as f64);
        let p7 = interp_point_off(p1, p2, 0.0, (w / 2.0 + SEP) * ds as f64);
        let p8 = interp_point_off(p1, p2, 1.0, (w / 2.0 + SEP) * ds as f64);
        // posts numbered so the lower-numbered points are on the bottom
        self.posts = [p3, p4, p1, p2];
        self.inner = [p7, p8, p5, p6];
    }

    fn reset(&mut self) {
        for v in self.b.volts.iter_mut() {
            *v = 0.0;
        }
        self.b.cur_count = 0.0;
        self.voltage_l.fill(0.0);
        self.voltage_r.fill(0.0);
        self.ptr = 0;
        self.last_step_t = -1.0;
        self.current1 = 0.0;
        self.current2 = 0.0;
        self.cur_count1 = 0.0;
        self.cur_count2 = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.setup_buffers(cx.time_step);
        let (n0, n1, n2, n3, n4, n5) = (
            self.b.nodes[0],
            self.b.nodes[1],
            self.b.nodes[2],
            self.b.nodes[3],
            self.b.nodes[4],
            self.b.nodes[5],
        );
        cx.stamp_voltage_source_var(n4, n0, self.volt_source1);
        cx.stamp_voltage_source_var(n5, n1, self.volt_source2);
        cx.stamp_resistor(n2, n4, self.imped);
        cx.stamp_resistor(n3, n5, self.imped);
    }

    fn start_iteration(&mut self, cx: &mut Cx) {
        // calculate voltages, currents sent over wire
        if self.voltage_l.is_empty() {
            cx.stop("Transmission line delay too large!");
            return;
        }
        self.voltage_l[self.ptr] =
            self.b.volts[2] - self.b.volts[0] + self.b.volts[2] - self.b.volts[4];
        self.voltage_r[self.ptr] =
            self.b.volts[3] - self.b.volts[1] + self.b.volts[3] - self.b.volts[5];
    }

    fn do_step(&mut self, cx: &mut Cx) {
        if self.voltage_l.is_empty() {
            cx.stop("Transmission line delay too large!");
            return;
        }
        let next_ptr = (self.ptr + 1) % self.len_steps;
        let (n0, n1, n4, n5) = (
            self.b.nodes[0],
            self.b.nodes[1],
            self.b.nodes[4],
            self.b.nodes[5],
        );
        cx.update_voltage_source(n4, n0, self.volt_source1, -self.voltage_r[next_ptr]);
        cx.update_voltage_source(n5, n1, self.volt_source2, -self.voltage_l[next_ptr]);
        if self.b.volts[0].abs() > 1e-5 || self.b.volts[1].abs() > 1e-5 {
            cx.stop("Need to ground transmission line!");
        }
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        // Cx has no timeStepCount; use sim time to detect repeated calls
        if cx.t == self.last_step_t {
            return;
        }
        self.last_step_t = cx.t;
        if self.len_steps > 0 {
            self.ptr = (self.ptr + 1) % self.len_steps;
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.b.set_bbox(
            self.posts[0].x,
            self.posts[0].y,
            self.posts[3].x,
            self.posts[3].y,
        );
        let segments = ((self.b.dn / 2.0) as usize).max(1);
        let ix0 = self.ptr + self.len_steps - 1;
        let segf = 1.0 / segments as f64;
        g.g.set_color(Color::DARK_GRAY);
        let (i2, i1) = (self.inner[2], self.inner[1]);
        g.g.fill_rect(i2.x, i2.y, i1.x - i2.x + 2, i1.y - i2.y + 2);
        for i in 0..4 {
            self.set_voltage_color(g, self.b.volts[i]);
            draw_thick_line(g, self.posts[i], self.inner[i]);
        }
        if !self.voltage_l.is_empty() && self.len_steps > 0 {
            for i in 0..segments {
                let ix1 =
                    (ix0 + self.len_steps - self.len_steps * i / segments) % self.len_steps;
                let ix2 = (ix0 + self.len_steps
                    - self.len_steps * (segments - 1 - i) / segments)
                    % self.len_steps;
                let v = (self.voltage_l[ix1] + self.voltage_r[ix2]) / 2.0;
                self.set_voltage_color(g, v);
                let (ia, ib) = (self.inner[0], self.inner[1]);
                let (ic, id) = (self.inner[2], self.inner[3]);
                let ps1 = interp_point(ia, ib, i as f64 * segf);
                let ps2 = interp_point(ic, id, i as f64 * segf);
                g.g.line(ps1.x, ps1.y, ps2.x, ps2.y);
                let ps1 = interp_point(ic, id, (i + 1) as f64 * segf);
                draw_thick_line(g, ps1, ps2);
            }
        }
        self.set_voltage_color(g, self.b.volts[0]);
        draw_thick_line(g, self.inner[0], self.inner[1]);
        self.draw_posts(g);

        self.cur_count1 = self.update_dot_count_cur(g, -self.current1, self.cur_count1);
        self.cur_count2 = self.update_dot_count_cur(g, self.current2, self.cur_count2);
        if !g.drag_elm_active {
            let (cc1, cc2) = (self.cur_count1, self.cur_count2);
            let (posts, inner) = (self.posts, self.inner);
            self.draw_dots(g, posts[0], inner[0], cc1);
            self.draw_dots(g, posts[2], inner[2], -cc1);
            self.draw_dots(g, posts[1], inner[1], -cc2);
            self.draw_dots(g, posts[3], inner[3], cc2);
        }
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("transmission line".to_string());
        arr.push(get_unit_text(self.imped, "\u{03a9}"));
        // use velocity factor for RG-58 cable (65%)
        arr.push(format!(
            "length = {}",
            get_unit_text(0.65 * 2.9979e8 * self.delay, "m")
        ));
        arr.push(format!("delay = {}", get_unit_text(self.delay, "s")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Delay (s)", self.delay)),
            1 => Some(EditInfo::value("Impedance (ohms)", self.imped)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if *x > 0.0 {
                if n == 0 {
                    self.delay = *x;
                } else if n == 1 {
                    self.imped = *x;
                }
                // buffers reallocated at next stamp with the sim time step
                self.voltage_l.clear();
                self.voltage_r.clear();
            }
        }
        false
    }
}
