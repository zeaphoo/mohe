//! Optocoupler element, port of OptocouplerElm.java.
//!
//! Java builds this as a CompositeElm ("DiodeElm 6 1\rCCCSElm 1 2 3 4\r
//! NTransistorElm 3 4 5", external nodes {6,2,4,5}); CCCSElm and the
//! composite machinery are inlined here.  Node layout: 0 = diode anode,
//! 1 = CCCS A-, 2 = CCCS O-/collector, 3 = emitter, 4 = internal (diode
//! cathode + CCCS A+), 5 = internal (CCCS O+ + base).

use super::diode::DiodeElm;
use super::expr::{parse_expr, Expr, ExprState};
use super::models::ModelRegistry;
use super::transistor::TransistorElm;
use super::{calc_arrow, draw_thick_line, draw_thick_polygon, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::color::Color;
use crate::draw::DrawCtx;
use crate::geom::Pt;
use crate::unitfmt::get_current_text;

// CTR curve from http://www.cel.com/pdf/appnotes/an3017.pdf
const CCCS_EXPR: &str = "max(0,min(.0001, select(i-.003, (-80000000000*(i)^5+800000000*(i)^4-3000000*(i)^3+5177.2*(i)^2+.2453*(i)-.00005)*1.04/700, (9000000*(i)^5-998113*(i)^4+42174*(i)^3-861.32*(i)^2+9.0836*(i)-.0078)*.945/700)))";

pub struct OptocouplerElm {
    pub b: ElmBase,
    pub diode: DiodeElm,
    pub transistor: TransistorElm,
    expr: Expr,
    expr_state: ExprState,
    cccs_vs: usize,
    in_current: f64,
    last_current: f64,
    out_current: f64,
    posts: [Pt; 4],
    stubs: [Pt; 4],
    rect: [Pt; 4],
    cur_counts: [f64; 4],
}

impl OptocouplerElm {
    pub fn new(x: i32, y: i32, models: &mut ModelRegistry) -> Self {
        let mut b = ElmBase::new(x, y, 0, 6);
        b.no_diagonal = true;
        let diode = DiodeElm::new(x, y, models);
        let mut transistor = TransistorElm::new(x, y, false, models);
        transistor.beta = 700.0;
        let mut e = OptocouplerElm {
            b,
            diode,
            transistor,
            expr: parse_expr(CCCS_EXPR).unwrap(),
            expr_state: ExprState::new(),
            cccs_vs: 0,
            in_current: 0.0,
            last_current: 0.0,
            out_current: 0.0,
            posts: [Pt::new(0, 0); 4],
            stubs: [Pt::new(0, 0); 4],
            rect: [Pt::new(0, 0); 4],
            cur_counts: [0.0; 4],
        };
        e.set_points();
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        _toks: &mut crate::dump::Toks,
        models: &mut ModelRegistry,
    ) -> Self {
        // Java dumps no sub-element state (dumpWithMask(0))
        let mut e = OptocouplerElm::new(x, y, models);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 6);
        e.b.no_diagonal = true;
        e.set_points();
        e
    }
}

impl CircuitElm for OptocouplerElm {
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
        ElmKind::Optocoupler
    }
    fn dump_type(&self) -> u32 {
        407
    }
    // Java CompositeElm.loadComposite sets FLAG_ESCAPE
    fn dump_flags(&self) -> u32 {
        self.b.flags | 1
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        4
    }
    fn internal_node_count(&self) -> usize {
        2
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn set_voltage_source(&mut self, _n: usize, v: usize) {
        self.cccs_vs = v;
    }
    fn set_current(&mut self, vn: usize, c: f64) {
        if vn == self.cccs_vs {
            self.in_current = c;
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        n1 / 2 == n2 / 2
    }

    fn set_node(&mut self, p: usize, n: usize) {
        self.b.nodes[p] = n;
        match p {
            0 => self.diode.set_node(0, n),
            2 => self.transistor.set_node(1, n),
            3 => self.transistor.set_node(2, n),
            4 => self.diode.set_node(1, n),
            5 => self.transistor.set_node(0, n),
            _ => {}
        }
    }

    fn set_node_voltage(&mut self, n: usize, v: f64) {
        self.b.volts[n] = v;
        match n {
            0 => {
                self.diode.b.volts[0] = v;
                self.diode.calculate_current();
            }
            4 => {
                self.diode.b.volts[1] = v;
                self.diode.calculate_current();
            }
            5 => self.transistor.b.volts[0] = v,
            2 => self.transistor.b.volts[1] = v,
            3 => self.transistor.b.volts[2] = v,
            _ => {}
        }
    }

    fn calculate_current(&mut self) {
        self.diode.calculate_current();
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        match n {
            0 => self.diode.get_current_into_node(0),
            1 => self.in_current,
            2 => -self.out_current + self.transistor.get_current_into_node(1),
            3 => self.transistor.get_current_into_node(2),
            _ => 0.0,
        }
    }

    fn get_power(&self) -> f64 {
        // Java CCCS getPower() is zero (its base current is never set)
        let v = &self.b.volts;
        (v[0] - v[4]) * self.diode.b.current + self.transistor.get_power()
    }

    fn reset(&mut self) {
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
        self.diode.reset();
        self.transistor.reset();
        self.cur_counts = [0.0; 4];
        self.in_current = 0.0;
        self.last_current = 0.0;
        self.out_current = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.diode.stamp(cx);
        // 0V source from CCCS A+ (internal) to A- so we can measure current
        let (na, nb) = (self.b.nodes[4], self.b.nodes[1]);
        cx.stamp_voltage_source(na, nb, self.cccs_vs, 0.0);
        cx.stamp_non_linear(self.b.nodes[5]);
        cx.stamp_non_linear(self.b.nodes[2]);
        self.transistor.stamp(cx);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.diode.do_step(cx);

        // CCCS (port of CCCSElm.doStep; never "broken" when embedded here)
        let cur = self.in_current;
        let converge_limit = if cx.sub_iterations < 10 {
            0.001
        } else if cx.sub_iterations < 200 {
            0.01
        } else {
            0.1
        } * 0.1;
        if (cur - self.last_current).abs() > converge_limit {
            cx.converged = false;
        }
        self.expr_state.values[0] = cur;
        self.expr_state.values[8] = cur;
        self.expr_state.t = cx.t;
        let v0 = self.expr.eval(&self.expr_state);
        let mut rs = v0;
        self.out_current = v0;
        let mut dv = cur - self.last_current;
        if dv.abs() < 1e-6 {
            dv = 1e-6;
        }
        self.expr_state.values[0] = cur;
        self.expr_state.values[8] = cur;
        let v = self.expr.eval(&self.expr_state);
        self.expr_state.values[0] = cur - dv;
        self.expr_state.values[8] = cur - dv;
        let v2 = self.expr.eval(&self.expr_state);
        let mut dx = (v - v2) / dv;
        if dx.abs() < 1e-6 {
            dx = if dx > 0.0 { 1e-6 } else { -1e-6 };
        }
        // output pair: O- = node 2, O+ = node 5
        let (no, ni) = (self.b.nodes[2], self.b.nodes[5]);
        cx.stamp_cccs(no, ni, self.cccs_vs, dx);
        rs -= dx * cur;
        self.expr_state.values[0] = cur;
        self.expr_state.values[8] = cur;
        cx.stamp_current_source(no, ni, rs);
        self.last_current = cur;

        self.transistor.do_step(cx);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        self.diode.step_finished(cx);
        self.transistor.step_finished(cx);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let cspc = 16;
        let cspc2 = 32;
        let x = self.b.x;
        let y = self.b.y;
        let x0 = x + cspc2;
        let y0 = y;
        let xr = x0 - cspc;
        let yr = y0 - cspc / 2;
        let xs = 2 * cspc2;
        let ys = 2 * cspc2 - cspc;
        self.rect = [
            Pt::new(xr, yr),
            Pt::new(xr + xs, yr),
            Pt::new(xr + xs, yr + ys),
            Pt::new(xr, yr + ys),
        ];
        self.b.set_bbox(xr, yr, xr + xs, yr + ys);
        for n in 0..4usize {
            let (dax, sx) = if n < 2 { (-1, 0) } else { (1, xs - cspc2) };
            let pos = (n % 2) as i32;
            let xa = x0 + cspc2 * pos + sx;
            let ya = y0 + cspc2 * pos;
            self.posts[n] = Pt::new(xa + dax * cspc2, ya);
            self.stubs[n] = Pt::new(xa + dax * cspc, ya);
        }
        let (p0, p1) = (self.posts[0], self.posts[1]);
        self.diode.set_position(p0.x + 32, p0.y, p1.x + 32, p1.y);
        self.diode.set_points();
        self.stubs[0] = self.diode.get_post(0);
        self.stubs[1] = self.diode.get_post(1);
        let p2 = self.posts[2];
        let p3 = self.posts[3];
        let midp = (p2.y + p3.y) / 2;
        self.transistor
            .set_position(p2.x - 40, midp, p2.x - 24, midp);
        self.transistor.set_points();
        self.stubs[2] = self.transistor.get_post(1);
        self.stubs[3] = self.transistor.get_post(2);
    }

    fn get_post(&self, n: usize) -> Pt {
        self.posts[n]
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        let rect = self.rect;
        draw_thick_polygon(g, &rect);
        for i in 0..4 {
            self.set_voltage_color(g, self.b.volts[i]);
            let (a, bp) = (self.posts[i], self.stubs[i]);
            draw_thick_line(g, a, bp);
            let cur = -self.get_current_into_node(i);
            let cc = self.update_dot_count_cur(g, cur, self.cur_counts[i]);
            self.cur_counts[i] = cc;
            self.draw_dots(g, a, bp, cc);
        }
        self.diode.draw(g);
        self.transistor.draw(g);
        self.draw_posts(g);
        // little arrows
        g.g.set_color(g.light_gray_color());
        let sx = self.stubs[0].x + 2;
        let sy = (self.stubs[0].y + self.stubs[1].y) / 2;
        for i in 0..2 {
            let yv = sy + i * 10 - 5;
            let p1 = Pt::new(sx, yv);
            let p2 = Pt::new(sx + 20, yv);
            let arrow = calc_arrow(p1, p2, 5.0, 2.0);
            g.g.fill_polygon(&arrow);
            g.g.line(sx + 10, yv, sx + 15, yv);
        }
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("optocoupler".to_string());
        arr.push(format!(
            "Iin = {}",
            get_current_text(self.get_current_into_node(0))
        ));
        arr.push(format!(
            "Iout = {}",
            get_current_text(self.get_current_into_node(2))
        ));
    }
}
