//! OTAElm (dump type 402): LM13700-style operational transconductance
//! amplifier built as a CompositeElm of transistors and rails. Port of OTAElm.java.

use super::composite::{strip_dump_prefix, CompositeState, FLAG_ESCAPE};
use super::{calc_arrow, draw_thick_circle, draw_thick_line, draw_thick_polygon, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{dump_elm, escape, Toks};
use crate::geom::{interp_point, interp_point2, interp_point_off, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};
use super::rail::RailElm;

const MODEL_STRING: &str = "RailElm 4\rRailElm 10\rNTransistorElm 1 2 3\rNTransistorElm 3 1 4\rNTransistorElm 3 3 4\rNTransistorElm 5 6 2\rNTransistorElm 7 8 2\rPTransistorElm 9 6 10\rPTransistorElm 9 9 10\rPTransistorElm 6 12 9\rPTransistorElm 11 8 10\rPTransistorElm 11 11 10\rPTransistorElm 8 13 11\rNTransistorElm 14 14 4\rNTransistorElm 14 12 4\rNTransistorElm 12 13 14\rNTransistorElm 15 15 5\rNTransistorElm 15 15 7";
const EXTERNAL_NODES: &[i32] = &[7, 5, 15, 1, 13];

const OP_HEIGHT: i32 = 32;
const OP_WIDTH: i32 = 32;
const CIRC_DIAM: i32 = 19;
const CIRC_OVERLAP: i32 = 8;

pub struct OTAElm {
    pub b: ElmBase,
    comp: Option<CompositeState>,
    posts: Vec<Pt>,
    pos_volt: f64,
    neg_volt: f64,
    in1p: [Pt; 2],
    in2p: [Pt; 2],
    in3p: [Pt; 2],
    in4p: [Pt; 2],
    textp: [Pt; 2],
    bar1: [Pt; 2],
    bar2: [Pt; 2],
    circ_cent: [Pt; 2],
    arrow1: Vec<Pt>,
    arrow2: Vec<Pt>,
    triangle: Vec<Pt>,
    point2bis: Pt,
    cur_counts: [f64; 4],
}

impl OTAElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = Self::blank(x, y, x, y, 0);
        e.build(None);
        e.init_rails();
        e
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut Toks) -> Self {
        let mut e = Self::blank(x, y, x2, y2, f);
        e.build(Some(toks));
        // read supply voltages back from the rail sub-elements
        let (mut nv, mut pv) = (None, None);
        if let Some(c) = e.comp.as_mut() {
            nv = c.elms.get_mut(0).and_then(|x| x.as_any_mut().downcast_mut::<RailElm>()).map(|r| r.max_voltage);
            pv = c.elms.get_mut(1).and_then(|x| x.as_any_mut().downcast_mut::<RailElm>()).map(|r| r.max_voltage);
        }
        if let Some(v) = nv {
            e.neg_volt = v;
        }
        if let Some(v) = pv {
            e.pos_volt = v;
        }
        e
    }

    fn blank(x: i32, y: i32, x2: i32, y2: i32, f: u32) -> Self {
        let mut b = ElmBase::from_dump(x, y, x2, y2, f, EXTERNAL_NODES.len());
        b.no_diagonal = true;
        OTAElm {
            b,
            comp: None,
            posts: vec![Pt::new(0, 0); 5],
            pos_volt: 9.0,
            neg_volt: -9.0,
            in1p: [Pt::new(0, 0); 2],
            in2p: [Pt::new(0, 0); 2],
            in3p: [Pt::new(0, 0); 2],
            in4p: [Pt::new(0, 0); 2],
            textp: [Pt::new(0, 0); 2],
            bar1: [Pt::new(0, 0); 2],
            bar2: [Pt::new(0, 0); 2],
            circ_cent: [Pt::new(0, 0); 2],
            arrow1: Vec::new(),
            arrow2: Vec::new(),
            triangle: Vec::new(),
            point2bis: Pt::new(0, 0),
            cur_counts: [0.0; 4],
        }
    }

    fn build(&mut self, st: Option<&mut Toks>) {
        let use_escape = self.b.flags & FLAG_ESCAPE != 0;
        match CompositeState::load_composite(st, MODEL_STRING, EXTERNAL_NODES, use_escape) {
            Ok(c) => self.comp = Some(c),
            Err(_) => self.comp = None,
        }
        self.b.flags |= FLAG_ESCAPE;
        let n = self.comp.as_ref().map(|c| c.num_nodes).unwrap_or(EXTERNAL_NODES.len());
        self.b.alloc_nodes(n);
        self.set_points();
    }

    fn init_rails(&mut self) {
        let nv = self.neg_volt;
        let pv = self.pos_volt;
        if let Some(c) = self.comp.as_mut() {
            if let Some(r0) = c.elms.get_mut(0).and_then(|x| x.as_any_mut().downcast_mut::<RailElm>()) {
                r0.max_voltage = nv;
            }
            if let Some(r1) = c.elms.get_mut(1).and_then(|x| x.as_any_mut().downcast_mut::<RailElm>()) {
                r1.max_voltage = pv;
            }
        }
    }
}

impl CircuitElm for OTAElm {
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
        ElmKind::Ota
    }
    fn dump_type(&self) -> u32 {
        402
    }
    fn dump_extra(&self) -> String {
        let mut s = String::new();
        if let Some(comp) = &self.comp {
            for ce in &comp.elms {
                let t = dump_elm(ce.as_ref());
                s.push(' ');
                s.push_str(&escape(&strip_dump_prefix(&t)));
            }
        }
        s
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        5
    }
    fn internal_node_count(&self) -> usize {
        match &self.comp {
            Some(c) => c.num_nodes - c.num_posts,
            None => 0,
        }
    }
    fn voltage_source_count(&self) -> usize {
        self.comp.as_ref().map(|c| c.voltage_source_count()).unwrap_or(0)
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        if let Some(c) = self.comp.as_mut() {
            c.set_voltage_source(n, v);
        }
    }
    fn set_node(&mut self, p: usize, n: usize) {
        if p < self.b.nodes.len() {
            self.b.nodes[p] = n;
        }
        if let Some(c) = self.comp.as_mut() {
            c.set_node(p, n);
        }
    }
    fn set_node_voltage(&mut self, n: usize, v: f64) {
        if n < self.b.volts.len() {
            self.b.volts[n] = v;
        }
        if let Some(c) = self.comp.as_mut() {
            c.set_node_voltage(n, v);
        }
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        match &self.comp {
            Some(c) => c.has_ground_connection(n1, &self.b.nodes),
            None => false,
        }
    }
    fn set_current(&mut self, vsn: usize, c: f64) {
        if let Some(comp) = self.comp.as_mut() {
            comp.set_current(vsn, c);
        }
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.comp.as_ref().map(|c| c.get_current_into_node(n)).unwrap_or(0.0)
    }
    fn get_power(&self) -> f64 {
        self.comp.as_ref().map(|c| c.get_power()).unwrap_or(0.0)
    }
    fn can_view_in_scope(&self) -> bool {
        false
    }
    fn reset(&mut self) {
        if let Some(c) = self.comp.as_mut() {
            c.reset();
        }
        for v in self.b.volts.iter_mut() {
            *v = 0.0;
        }
        self.cur_counts = [0.0; 4];
    }
    fn stamp(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.stamp(cx);
        }
    }
    fn start_iteration(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.start_iteration(cx);
        }
    }
    fn do_step(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.do_step(cx);
        }
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.step_finished(cx);
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let ww = OP_WIDTH as f64;
        let wtot = ww * 2.0 + 2.0 * CIRC_DIAM as f64 - CIRC_OVERLAP as f64;
        if self.b.dn > wtot {
            self.b.lead1 = interp_point(self.b.point1, self.b.point2, 1.0 - wtot / self.b.dn);
            self.b.lead2 = self.b.point2;
            self.point2bis = self.b.point2;
        } else {
            self.b.lead1 = self.b.point1;
            self.b.lead2 = interp_point(self.b.point1, self.b.point2, wtot / self.b.dn);
            self.point2bis = self.b.lead2;
        }
        let hs = (OP_HEIGHT * self.b.dsign) as f64;
        let (a, b) = interp_point2(self.b.point1, self.point2bis, 0.0, hs);
        self.in1p[0] = a;
        self.in2p[0] = b;
        let (a, b) = interp_point2(self.b.lead1, self.b.lead2, 0.0, hs);
        self.in1p[1] = a;
        self.in2p[1] = b;
        let (a, b) = interp_point2(self.b.lead1, self.b.lead2, 0.1, hs);
        self.textp[0] = a;
        self.textp[1] = b;
        self.in3p[0] = self.b.point1;
        self.in3p[1] = self.b.lead1;
        self.in4p[0] = interp_point_off(self.b.lead1, self.b.lead2, 1.0 - 16.0 / wtot, 32.0);
        self.in4p[1] = interp_point_off(self.b.lead1, self.b.lead2, 1.0 - 16.0 / wtot, 8.0);
        let (t0, t1) = interp_point2(self.b.lead1, self.b.lead2, 0.0, 3.0 * hs / 2.0);
        let t2 = interp_point(self.b.lead1, self.b.lead2, 2.0 * ww / wtot);
        self.triangle = vec![t0, t1, t2];
        self.circ_cent[0] = interp_point(self.b.lead1, self.b.lead2, 1.0 - CIRC_DIAM as f64 / (2.0 * wtot));
        self.circ_cent[1] = interp_point(
            self.b.lead1,
            self.b.lead2,
            1.0 - (3.0 * CIRC_DIAM as f64 / 2.0 - CIRC_OVERLAP as f64) / wtot,
        );
        let d1 = interp_point(self.in3p[1], self.in1p[1], 0.3333);
        let d2 = interp_point(self.in3p[1], self.in1p[1], 0.6666);
        self.arrow1 = calc_arrow(d1, d2, 8.0, 4.0);
        let (b0, b1) = interp_point2(d1, d2, 1.0, 4.0);
        self.bar1 = [b0, b1];
        let d1 = interp_point(self.in3p[1], self.in2p[1], 0.3333);
        let d2 = interp_point(self.in3p[1], self.in2p[1], 0.6666);
        self.arrow2 = calc_arrow(d1, d2, 8.0, 4.0);
        let (b0, b1) = interp_point2(d1, d2, 1.0, 4.0);
        self.bar2 = [b0, b1];
        self.posts[0] = self.in1p[0];
        self.posts[1] = self.in2p[0];
        self.posts[2] = self.in3p[0];
        self.posts[3] = self.in4p[0];
        self.posts[4] = self.point2bis;
        self.b.set_bbox_w(self.b.point1, self.b.point2, 3.0 * OP_HEIGHT as f64 / 2.0);
    }

    fn get_post(&self, n: usize) -> Pt {
        self.posts.get(n).copied().unwrap_or(Pt::new(0, 0))
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.set_voltage_color(g, self.b.volts.get(0).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in1p[0], self.in1p[1]);
        self.set_voltage_color(g, self.b.volts.get(1).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in2p[0], self.in2p[1]);
        self.set_voltage_color(g, self.b.volts.get(2).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in3p[0], self.in3p[1]);
        self.set_voltage_color(g, self.b.volts.get(3).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in4p[0], self.in4p[1]);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        self.set_power_color_w(g, 1.0);
        let tri = self.triangle.clone();
        draw_thick_polygon(g, &tri);
        let a1 = self.arrow1.clone();
        g.g.fill_polygon(&a1);
        let a2 = self.arrow2.clone();
        g.g.fill_polygon(&a2);
        draw_thick_line(g, self.bar1[0], self.bar1[1]);
        draw_thick_line(g, self.bar2[0], self.bar2[1]);
        draw_thick_circle(g, self.circ_cent[0].x, self.circ_cent[0].y, CIRC_DIAM as f64 / 2.0);
        draw_thick_circle(g, self.circ_cent[1].x, self.circ_cent[1].y, CIRC_DIAM as f64 / 2.0);
        g.g.text("+", self.textp[0].x as f64, self.textp[0].y as f64 - 2.0 + 14.0 / 3.0, 14.0);
        g.g.text("-", self.textp[1].x as f64, self.textp[1].y as f64 + 14.0 / 3.0, 14.0);
        self.cur_counts[0] = self.update_dot_count_cur(g, -self.get_current_into_node(0), self.cur_counts[0]);
        self.draw_dots(g, self.in1p[0], self.in1p[1], self.cur_counts[0]);
        self.cur_counts[1] = self.update_dot_count_cur(g, -self.get_current_into_node(1), self.cur_counts[1]);
        self.draw_dots(g, self.in2p[0], self.in2p[1], self.cur_counts[0]);
        self.cur_counts[2] = self.update_dot_count_cur(g, -self.get_current_into_node(2), self.cur_counts[2]);
        self.draw_dots(g, self.in3p[0], self.in3p[1], self.cur_counts[2]);
        self.cur_counts[3] = self.update_dot_count_cur(g, -self.get_current_into_node(3), self.cur_counts[3]);
        self.draw_dots(g, self.in4p[0], self.in4p[1], self.cur_counts[3]);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("OTA (LM13700 style)".to_string());
        arr.push(format!("Iabc = {}", get_current_text(-self.get_current_into_node(3))));
        arr.push(format!(
            "V+ - V- = {}",
            get_voltage_text(
                self.b.volts.get(0).copied().unwrap_or(0.0) - self.b.volts.get(1).copied().unwrap_or(0.0)
            )
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Positive Supply Voltage (5-20V)", self.pos_volt)),
            1 => Some(EditInfo::value("Negative Supply Voltage (V)", self.neg_volt)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if n == 0 {
                self.pos_volt = *x;
            }
            if n == 1 {
                self.neg_volt = *x;
            }
            self.init_rails();
            return true;
        }
        false
    }
}
