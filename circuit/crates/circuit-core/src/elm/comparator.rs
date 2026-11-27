//! ComparatorElm (dump type 401): CompositeElm built from an op-amp plus an
//! analog switch. Port of ComparatorElm.java.

use super::composite::{strip_dump_prefix, CompositeState, FLAG_ESCAPE};
use super::{draw_thick_line, draw_thick_polygon, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{dump_elm, escape, Toks};
use crate::geom::{interp_point, interp_point2, Pt};
use crate::unitfmt::get_voltage_text;

const MODEL_STRING: &str = "OpAmpElm 1 2 3\rAnalogSwitchElm 4 5 3\rGroundElm 5";
const EXTERNAL_NODES: &[i32] = &[2, 1, 4];
const FLAG_SMALL: u32 = 2;

pub struct ComparatorElm {
    pub b: ElmBase,
    comp: Option<CompositeState>,
    posts: Vec<Pt>,
    opsize: i32,
    opheight: i32,
    opwidth: i32,
    in1p: [Pt; 2],
    in2p: [Pt; 2],
    textp: [Pt; 3],
    triangle: Vec<Pt>,
    cur_count: f64,
}

impl ComparatorElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = Self::blank(x, y, x, y, 0);
        e.set_size(2);
        e.build(None);
        e
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut Toks) -> Self {
        let mut e = Self::blank(x, y, x2, y2, f);
        e.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.build(Some(toks));
        e
    }

    fn blank(x: i32, y: i32, x2: i32, y2: i32, f: u32) -> Self {
        let mut b = ElmBase::from_dump(x, y, x2, y2, f, EXTERNAL_NODES.len());
        b.no_diagonal = true;
        ComparatorElm {
            b,
            comp: None,
            posts: vec![Pt::new(0, 0); 3],
            opsize: 2,
            opheight: 16,
            opwidth: 26,
            in1p: [Pt::new(0, 0); 2],
            in2p: [Pt::new(0, 0); 2],
            textp: [Pt::new(0, 0); 3],
            triangle: Vec::new(),
            cur_count: 0.0,
        }
    }

    fn set_size(&mut self, s: i32) {
        self.opsize = s;
        self.opheight = 8 * s;
        self.opwidth = 13 * s;
        self.b.flags = (self.b.flags & !FLAG_SMALL) | if s == 1 { FLAG_SMALL } else { 0 };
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
}

impl CircuitElm for ComparatorElm {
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
        ElmKind::Comparator
    }
    fn dump_type(&self) -> u32 {
        401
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
        3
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
        self.cur_count = 0.0;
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
        let mut ww = self.opwidth as f64;
        if ww > self.b.dn / 2.0 {
            ww = self.b.dn / 2.0;
        }
        self.b.calc_leads(ww * 2.0);
        let hs = self.opheight * self.b.dsign;
        let (a, b) = interp_point2(self.b.point1, self.b.point2, 0.0, hs as f64);
        self.in1p[0] = a;
        self.in2p[0] = b;
        let (a, b) = interp_point2(self.b.lead1, self.b.lead2, 0.0, hs as f64);
        self.in1p[1] = a;
        self.in2p[1] = b;
        let (a, b) = interp_point2(self.b.lead1, self.b.lead2, 0.2, hs as f64);
        self.textp[0] = a;
        self.textp[1] = b;
        self.textp[2] = interp_point(self.b.lead1, self.b.lead2, 0.5);
        let (t0, t1) = interp_point2(self.b.lead1, self.b.lead2, 0.0, (hs * 2) as f64);
        self.triangle = vec![t0, t1, self.b.lead2];
        self.posts[0] = self.in1p[0];
        self.posts[1] = self.in2p[0];
        self.posts[2] = self.b.point2;
        self.b.set_bbox_w(self.b.point1, self.b.point2, (self.opheight * 2) as f64);
    }

    fn get_post(&self, n: usize) -> Pt {
        self.posts.get(n).copied().unwrap_or(Pt::new(0, 0))
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.set_voltage_color(g, self.b.volts.get(0).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in1p[0], self.in1p[1]);
        self.set_voltage_color(g, self.b.volts.get(1).copied().unwrap_or(0.0));
        draw_thick_line(g, self.in2p[0], self.in2p[1]);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        self.set_power_color_w(g, 1.0);
        let tri = self.triangle.clone();
        draw_thick_polygon(g, &tri);
        let fsz = if self.opsize == 2 { 14.0 } else { 10.0 };
        g.g.text("-", self.textp[0].x as f64, self.textp[0].y as f64 - 2.0 + fsz / 3.0, fsz);
        g.g.text("+", self.textp[1].x as f64, self.textp[1].y as f64 + fsz / 3.0, fsz);
        g.g.text("\u{2265}?", self.textp[2].x as f64, self.textp[2].y as f64 + fsz / 3.0, fsz);
        self.set_voltage_color(g, self.b.volts.get(2).copied().unwrap_or(0.0));
        draw_thick_line(g, self.b.lead2, self.b.point2);
        self.cur_count = self.update_dot_count_cur(g, -self.get_current_into_node(2), self.cur_count);
        self.draw_dots(g, self.b.point2, self.b.lead2, self.cur_count);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("Comparator".to_string());
        arr.push(format!("V+ = {}", get_voltage_text(self.b.volts.get(1).copied().unwrap_or(0.0))));
        arr.push(format!("V- = {}", get_voltage_text(self.b.volts.get(0).copied().unwrap_or(0.0))));
    }

    fn get_edit_info(&self, _n: usize) -> Option<EditInfo> {
        None
    }
    fn set_edit_value(&mut self, _n: usize, _v: &EditValue) -> bool {
        false
    }
}
