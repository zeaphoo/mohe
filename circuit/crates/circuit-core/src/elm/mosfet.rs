//! MosfetElm, port of MosfetElm.java (NMosfetElm/PMosfetElm both dump as 'f').

use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

use super::diode::Diode;
use super::{
    calc_arrow, draw_thick_circle, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind,
    CircuitElm,
};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, sign, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub const FLAG_PNP: u32 = 1;
pub const FLAG_SHOWVT: u32 = 2;
pub const FLAG_DIGITAL: u32 = 4;
pub const FLAG_FLIP: u32 = 8;
pub const FLAG_HIDE_BULK: u32 = 16;
pub const FLAG_BODY_DIODE: u32 = 32;
pub const FLAG_BODY_TERMINAL: u32 = 64;
pub const FLAGS_GLOBAL: u32 = FLAG_HIDE_BULK | FLAG_DIGITAL;

// Java static globalFlags / lastBeta
static GLOBAL_FLAGS: AtomicI32 = AtomicI32::new(0);
static LAST_BETA: AtomicU64 = AtomicU64::new(0); // f64 bits

fn global_flags() -> u32 {
    GLOBAL_FLAGS.load(Ordering::Relaxed) as u32
}
fn set_global_flags(f: u32) {
    GLOBAL_FLAGS.store(f as i32, Ordering::Relaxed);
}
fn last_beta() -> f64 {
    f64::from_bits(LAST_BETA.load(Ordering::Relaxed))
}
fn set_last_beta(b: f64) {
    LAST_BETA.store(b.to_bits(), Ordering::Relaxed);
}

fn backward_compat_beta() -> f64 {
    0.02
}
fn default_threshold() -> f64 {
    1.5
}
fn default_beta() -> f64 {
    let lb = last_beta();
    if lb == 0.0 {
        backward_compat_beta()
    } else {
        lb
    }
}

fn default_diode() -> Diode {
    let mut d = Diode::new();
    d.setup_for_default_model();
    d
}

pub struct MosfetElm {
    pub b: ElmBase,
    pub pnp: i32, // 1 = N-channel, -1 = P-channel
    pub vt: f64,
    pub beta: f64,
    body_terminal: usize,
    diode_b1: Diode,
    diode_b2: Diode,
    pub diode_current1: f64,
    pub diode_current2: f64,
    curcount_body1: f64,
    curcount_body2: f64,
    lastv0: f64,
    lastv1: f64,
    lastv2: f64,
    pub ids: f64,
    pub mode: i32,
    pub gm: f64,
    src: [Pt; 3],
    drn: [Pt; 3],
    gate: [Pt; 3],
    body: [Pt; 2],
    arrow_poly: Vec<Pt>,
    pcircle: Pt,
    pcircler: i32,
}

impl MosfetElm {
    pub fn new(x: i32, y: i32, pnp_flag: bool) -> Self {
        let mut flags = if pnp_flag { FLAG_PNP } else { 0 };
        flags |= FLAG_BODY_DIODE;
        let mut b = ElmBase::new(x, y, flags, 3);
        b.no_diagonal = true;
        MosfetElm {
            b,
            pnp: if pnp_flag { -1 } else { 1 },
            vt: default_threshold(),
            beta: default_beta(),
            body_terminal: 1,
            diode_b1: default_diode(),
            diode_b2: default_diode(),
            diode_current1: 0.0,
            diode_current2: 0.0,
            curcount_body1: 0.0,
            curcount_body2: 0.0,
            lastv0: 0.0,
            lastv1: 0.0,
            lastv2: 0.0,
            ids: 0.0,
            mode: 0,
            gm: 0.0,
            src: [Pt::new(0, 0); 3],
            drn: [Pt::new(0, 0); 3],
            gate: [Pt::new(0, 0); 3],
            body: [Pt::new(0, 0); 2],
            arrow_poly: Vec::new(),
            pcircle: Pt::new(0, 0),
            pcircler: 0,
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
        let pnp = if f & FLAG_PNP != 0 { -1 } else { 1 };
        let vt = toks.next_f64().unwrap_or(default_threshold());
        let beta = toks.next_f64().unwrap_or(backward_compat_beta());
        set_global_flags(f & FLAGS_GLOBAL);
        let n = if f & FLAG_BODY_TERMINAL != 0 { 4 } else { 3 };
        let mut b = ElmBase::from_dump(x, y, x2, y2, f, n);
        b.no_diagonal = true;
        MosfetElm {
            b,
            pnp,
            vt,
            beta,
            body_terminal: 1,
            diode_b1: default_diode(),
            diode_b2: default_diode(),
            diode_current1: 0.0,
            diode_current2: 0.0,
            curcount_body1: 0.0,
            curcount_body2: 0.0,
            lastv0: 0.0,
            lastv1: 0.0,
            lastv2: 0.0,
            ids: 0.0,
            mode: 0,
            gm: 0.0,
            src: [Pt::new(0, 0); 3],
            drn: [Pt::new(0, 0); 3],
            gate: [Pt::new(0, 0); 3],
            body: [Pt::new(0, 0); 2],
            arrow_poly: Vec::new(),
            pcircle: Pt::new(0, 0),
            pcircler: 0,
        }
    }

    pub fn draw_digital(&self) -> bool {
        self.b.flags & FLAG_DIGITAL != 0
    }
    pub fn show_bulk(&self) -> bool {
        self.b.flags & (FLAG_DIGITAL | FLAG_HIDE_BULK) == 0
    }
    pub fn do_body_diode(&self) -> bool {
        self.b.flags & FLAG_BODY_DIODE != 0 && self.show_bulk()
    }
    pub fn has_body_terminal(&self) -> bool {
        self.b.flags & FLAG_BODY_TERMINAL != 0 && self.do_body_diode()
    }

    fn non_convergence(&self, last: f64, now: f64, sub_iterations: usize) -> bool {
        let mut diff = (last - now).abs();
        // high beta MOSFETs are more sensitive to small differences
        if self.beta > 1.0 {
            diff *= 100.0;
        }
        if diff < 0.01 {
            return false;
        }
        if sub_iterations > 10 && diff < now.abs() * 0.001 {
            return false;
        }
        if sub_iterations > 100 && diff < 0.01 + (sub_iterations - 100) as f64 * 0.0001 {
            return false;
        }
        true
    }

    // called from doStep (finished=false) and stepFinished (finished=true)
    fn calculate(&mut self, cx: &mut Cx, finished: bool) {
        let mut vs = [self.b.volts[0], self.b.volts[1], self.b.volts[2]];
        if !finished {
            // limit voltage changes to .5V
            if vs[1] > self.lastv1 + 0.5 {
                vs[1] = self.lastv1 + 0.5;
            }
            if vs[1] < self.lastv1 - 0.5 {
                vs[1] = self.lastv1 - 0.5;
            }
            if vs[2] > self.lastv2 + 0.5 {
                vs[2] = self.lastv2 + 0.5;
            }
            if vs[2] < self.lastv2 - 0.5 {
                vs[2] = self.lastv2 - 0.5;
            }
        }

        let mut source = 1usize;
        let mut drain = 2usize;
        // if source voltage > drain (for N-channel), swap source and drain
        if self.pnp as f64 * vs[1] > self.pnp as f64 * vs[2] {
            source = 2;
            drain = 1;
        }
        let gate = 0usize;
        let vgs0 = vs[gate] - vs[source];
        let vds0 = vs[drain] - vs[source];
        if !finished
            && (self.non_convergence(self.lastv1, vs[1], cx.sub_iterations)
                || self.non_convergence(self.lastv2, vs[2], cx.sub_iterations)
                || self.non_convergence(self.lastv0, vs[0], cx.sub_iterations))
        {
            cx.converged = false;
        }
        self.lastv0 = vs[0];
        self.lastv1 = vs[1];
        self.lastv2 = vs[2];
        let realvgs = vgs0;
        let realvds = vds0;
        let vgs = vgs0 * self.pnp as f64;
        let vds = vds0 * self.pnp as f64;
        self.ids = 0.0;
        self.gm = 0.0;
        let gds;
        if vgs < self.vt {
            // should be all zero, but that causes a singular matrix;
            // treat as a large resistor instead
            gds = 1e-8;
            self.ids = vds * gds;
            self.mode = 0;
        } else if vds < vgs - self.vt {
            // linear
            self.ids = self.beta * ((vgs - self.vt) * vds - vds * vds * 0.5);
            self.gm = self.beta * vds;
            gds = self.beta * (vgs - vds - self.vt);
            self.mode = 1;
        } else {
            // saturation
            self.gm = self.beta * (vgs - self.vt);
            gds = 1e-8;
            self.ids = 0.5 * self.beta * (vgs - self.vt) * (vgs - self.vt)
                + (vds - (vgs - self.vt)) * gds;
            self.mode = 2;
        }

        let bt = self.body_terminal;
        if self.do_body_diode() {
            let vb = self.b.volts[bt];
            let vd1 = self.pnp as f64 * (vb - self.b.volts[1]);
            self.diode_b1.do_step(cx, vd1);
            self.diode_current1 = self.diode_b1.calculate_current(vd1) * self.pnp as f64;
            let vd2 = self.pnp as f64 * (vb - self.b.volts[2]);
            self.diode_b2.do_step(cx, vd2);
            self.diode_current2 = self.diode_b2.calculate_current(vd2) * self.pnp as f64;
        } else {
            self.diode_current1 = 0.0;
            self.diode_current2 = 0.0;
        }

        let ids0 = self.ids;

        // flip ids if we swapped source and drain above
        if (source == 2 && self.pnp == 1) || (source == 1 && self.pnp == -1) {
            self.ids = -self.ids;
        }

        if finished {
            return;
        }

        let rs = -self.pnp as f64 * ids0 + gds * realvds + self.gm * realvgs;
        let (nd, ns, ng) = (
            self.b.nodes[drain],
            self.b.nodes[source],
            self.b.nodes[gate],
        );
        cx.stamp_matrix(nd, nd, gds);
        cx.stamp_matrix(nd, ns, -gds - self.gm);
        cx.stamp_matrix(nd, ng, self.gm);
        cx.stamp_matrix(ns, nd, -gds);
        cx.stamp_matrix(ns, ns, gds + self.gm);
        cx.stamp_matrix(ns, ng, -self.gm);
        cx.stamp_right_side(nd, rs);
        cx.stamp_right_side(ns, -rs);
    }
}

impl CircuitElm for MosfetElm {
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
        if self.pnp == -1 {
            ElmKind::PMosfet
        } else {
            ElmKind::NMosfet
        }
    }
    fn dump_type(&self) -> u32 {
        b'f' as u32
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {}",
            crate::dump::fmt_f64(self.vt),
            crate::dump::fmt_f64(self.beta)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        if self.has_body_terminal() {
            4
        } else {
            3
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        !(n1 == 0 || n2 == 0)
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[2] - self.b.volts[1]
    }
    fn get_current(&self) -> f64 {
        self.ids
    }
    fn get_power(&self) -> f64 {
        let bt = self.body_terminal;
        self.ids * (self.b.volts[2] - self.b.volts[1])
            - self.diode_current1 * (self.b.volts[1] - self.b.volts[bt])
            - self.diode_current2 * (self.b.volts[2] - self.b.volts[bt])
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            0.0
        } else if n == 3 {
            -self.diode_current1 - self.diode_current2
        } else if n == 1 {
            self.ids + self.diode_current1
        } else {
            -self.ids + self.diode_current2
        }
    }
    fn can_view_in_scope(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.lastv0 = 0.0;
        self.lastv1 = 0.0;
        self.lastv2 = 0.0;
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
        self.diode_b1.reset();
        self.diode_b2.reset();
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[1]);
        cx.stamp_non_linear(self.b.nodes[2]);

        self.body_terminal = if self.has_body_terminal() {
            3
        } else if self.pnp == -1 {
            2
        } else {
            1
        };

        if self.do_body_diode() {
            let bt = self.body_terminal;
            let (n1, n2, nb) = (self.b.nodes[1], self.b.nodes[2], self.b.nodes[bt]);
            if self.pnp == -1 {
                // p-channel: diodes conduct when S or D are higher than body
                self.diode_b1.stamp(cx, n1, nb);
                self.diode_b2.stamp(cx, n2, nb);
            } else {
                // n-channel: diodes conduct when body is higher than S or D
                self.diode_b1.stamp(cx, nb, n1);
                self.diode_b2.stamp(cx, nb, n2);
            }
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.calculate(cx, false);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        self.calculate(cx, true);
        // fix current if body is connected to source or drain
        if self.body_terminal == 1 {
            self.diode_current1 = -self.diode_current2;
        }
        if self.body_terminal == 2 {
            self.diode_current2 = -self.diode_current1;
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();

        // these two flags apply to all mosfets (Java static globalFlags)
        self.b.flags &= !FLAGS_GLOBAL;
        self.b.flags |= global_flags();

        let hs = 16.0;
        let mut hs2 = hs * self.b.dsign as f64;
        if self.b.flags & FLAG_FLIP != 0 {
            hs2 = -hs2;
        }
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        (self.src[0], self.drn[0]) = interp_point2(p1, p2, 1.0, -hs2);
        (self.src[1], self.drn[1]) = interp_point2(p1, p2, 1.0 - 22.0 / dn, -hs2);
        (self.src[2], self.drn[2]) = interp_point2(p1, p2, 1.0 - 22.0 / dn, -hs2 * 4.0 / 3.0);

        (self.gate[0], self.gate[2]) = interp_point2(p1, p2, 1.0 - 28.0 / dn, hs2 / 2.0);
        self.gate[1] = interp_point(self.gate[0], self.gate[2], 0.5);

        if self.show_bulk() {
            self.body[0] = interp_point(self.src[0], self.drn[0], 0.5);
            self.body[1] = interp_point(self.src[1], self.drn[1], 0.5);
        }

        if !self.draw_digital() {
            self.arrow_poly = if self.pnp == 1 {
                if !self.show_bulk() {
                    calc_arrow(self.src[1], self.src[0], 10.0, 4.0)
                } else {
                    calc_arrow(self.body[0], self.body[1], 12.0, 5.0)
                }
            } else if !self.show_bulk() {
                calc_arrow(self.drn[0], self.drn[1], 12.0, 5.0)
            } else {
                calc_arrow(self.body[1], self.body[0], 12.0, 5.0)
            };
        } else if self.pnp == -1 {
            self.gate[1] = interp_point(p1, p2, 1.0 - 36.0 / dn);
            let dist = if self.b.dsign < 0 { 32.0 } else { 31.0 };
            self.pcircle = interp_point(p1, p2, 1.0 - dist / dn);
            self.pcircler = 3;
        }
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 1 {
            self.src[0]
        } else if n == 2 {
            self.drn[0]
        } else {
            self.body[0]
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        // pick up global flags changes
        if self.b.flags & FLAGS_GLOBAL != global_flags() {
            self.set_points();
        }

        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 16.0);

        // source/drain terminals
        self.set_voltage_color(g, self.b.volts[1]);
        draw_thick_line(g, self.src[0], self.src[1]);
        self.set_voltage_color(g, self.b.volts[2]);
        draw_thick_line(g, self.drn[0], self.drn[1]);

        // line connecting source and drain
        let segments = 6;
        self.set_power_color(g);
        let power = g.show_power;
        let segf = 1.0 / segments as f64;
        let enhancement = self.vt > 0.0 && self.show_bulk();
        let (s1, d1) = (self.src[1], self.drn[1]);
        let v1 = self.b.volts[1];
        let v2 = self.b.volts[2];
        for i in 0..segments {
            if (i == 1 || i == 4) && enhancement {
                continue;
            }
            let v = v1 + (v2 - v1) * i as f64 / segments as f64;
            if !power {
                self.set_voltage_color(g, v);
            }
            let ps1 = interp_point(s1, d1, i as f64 * segf);
            let ps2 = interp_point(s1, d1, (i + 1) as f64 * segf);
            draw_thick_line(g, ps1, ps2);
        }

        // little extensions of that line
        if !power {
            self.set_voltage_color(g, v1);
        }
        draw_thick_line(g, self.src[1], self.src[2]);
        if !power {
            self.set_voltage_color(g, v2);
        }
        draw_thick_line(g, self.drn[1], self.drn[2]);

        // bulk connection
        if self.show_bulk() {
            self.set_voltage_color(g, self.b.volts[self.body_terminal]);
            if !self.has_body_terminal() {
                draw_thick_line(
                    g,
                    if self.pnp == -1 { self.drn[0] } else { self.src[0] },
                    self.body[0],
                );
            }
            draw_thick_line(g, self.body[0], self.body[1]);
        }

        // arrow
        if !self.draw_digital() {
            self.set_voltage_color(g, self.b.volts[self.body_terminal]);
            let ap = self.arrow_poly.clone();
            g.g.fill_polygon(&ap);
        }
        if power {
            g.g.set_color(Color::GRAY);
        }

        // gate
        self.set_voltage_color(g, self.b.volts[0]);
        draw_thick_line(g, p1, self.gate[1]);
        draw_thick_line(g, self.gate[0], self.gate[2]);
        if self.draw_digital() && self.pnp == -1 {
            draw_thick_circle(g, self.pcircle.x, self.pcircle.y, self.pcircler as f64);
        }

        if self.b.flags & FLAG_SHOWVT != 0 {
            let s = format!("{}", self.vt * self.pnp as f64);
            g.g.set_color(g.white_color());
            let w = g.g.text_width(&s, g.font_size);
            g.g.text(
                &s,
                (self.b.x2 + 2) as f64 - w / 2.0,
                self.b.y2 as f64,
                g.font_size,
            );
        }
        self.b.cur_count = self.update_dot_count_cur(g, -self.ids, self.b.cur_count);
        let cc = self.b.cur_count;
        self.draw_dots(g, self.src[0], self.src[1], cc);
        self.draw_dots(g, self.src[1], self.drn[1], cc);
        self.draw_dots(g, self.drn[1], self.drn[0], cc);

        if self.show_bulk() {
            self.curcount_body1 =
                self.update_dot_count_cur(g, self.diode_current1, self.curcount_body1);
            self.curcount_body2 =
                self.update_dot_count_cur(g, self.diode_current2, self.curcount_body2);
            self.draw_dots(g, self.src[0], self.body[0], -self.curcount_body1);
            self.draw_dots(g, self.body[0], self.drn[0], self.curcount_body2);
        }

        // label pins when highlighted
        if self.needs_highlight() || g.drag_elm_active {
            g.g.set_color(g.white_color());
            let dsx = sign(self.b.dx);
            let dsyn = if self.b.dy == 0 { 0 } else { 1 };
            let sz = g.font_size;
            let gx = self.gate[1].x - if self.b.dx < 0 { -2 } else { 12 };
            let gy = self.gate[1].y + if self.b.dy > 0 { -5 } else { 12 };
            g.g.text("G", gx as f64, gy as f64, sz);
            let off = 9 * (dsx - dsyn * self.pnp);
            g.g.text(
                if self.pnp == -1 { "D" } else { "S" },
                (self.src[0].x - 3 + off) as f64,
                (self.src[0].y + 4) as f64,
                sz,
            );
            g.g.text(
                if self.pnp == -1 { "S" } else { "D" },
                (self.drn[0].x - 3 + off) as f64,
                (self.drn[0].y + 4) as f64,
                sz,
            );
            if self.has_body_terminal() {
                g.g.text(
                    "B",
                    (self.body[0].x - 3 + off) as f64,
                    (self.body[0].y + 4) as f64,
                    sz,
                );
            }
        }

        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(format!(
            "{}MOSFET (Vt={}, β={})",
            if self.pnp == -1 { "p-" } else { "n-" },
            get_voltage_text(self.pnp as f64 * self.vt),
            self.beta
        ));
        arr.push(format!(
            "{} = {}",
            if self.pnp == 1 { "Ids" } else { "Isd" },
            get_current_text(self.ids)
        ));
        arr.push(format!(
            "Vgs = {}",
            get_voltage_text(self.b.volts[0] - self.b.volts[if self.pnp == -1 { 2 } else { 1 }])
        ));
        arr.push(format!(
            "{} = {}",
            if self.pnp == 1 { "Vds" } else { "Vsd" },
            get_voltage_text(self.b.volts[2] - self.b.volts[1])
        ));
        arr.push(match self.mode {
            0 => "off".to_string(),
            1 => "linear".to_string(),
            _ => "saturation".to_string(),
        });
        arr.push(format!("gm = {}", super::get_unit_text(self.gm, "A/V")));
        arr.push(format!(
            "P = {}",
            super::get_unit_text(self.get_power(), "W")
        ));
        if self.show_bulk() {
            let ib = if self.body_terminal == 1 {
                -self.diode_current1
            } else if self.body_terminal == 2 {
                self.diode_current2
            } else {
                -self.pnp as f64 * (self.diode_current1 + self.diode_current2)
            };
            arr.push(format!("Ib = {}", super::get_unit_text(ib, "A")));
        }
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("Threshold Voltage", self.pnp as f64 * self.vt))
        } else if n == 1 {
            Some(EditInfo::value("Beta", self.beta))
        } else if n == 2 {
            Some(EditInfo::checkbox("Show Bulk", self.show_bulk()))
        } else if n == 3 {
            Some(EditInfo::checkbox("Swap D/S", self.b.flags & FLAG_FLIP != 0))
        } else if n == 4 && !self.show_bulk() {
            Some(EditInfo::checkbox("Digital Symbol", self.draw_digital()))
        } else if n == 4 {
            Some(EditInfo::checkbox(
                "Simulate Body Diode",
                self.b.flags & FLAG_BODY_DIODE != 0,
            ))
        } else if n == 5 && self.do_body_diode() {
            Some(EditInfo::checkbox(
                "Body Terminal",
                self.b.flags & FLAG_BODY_TERMINAL != 0,
            ))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        let mut new_dialog = false;
        if n == 0 {
            if let EditValue::Num(x) = v {
                self.vt = self.pnp as f64 * *x;
            }
        } else if n == 1 {
            if let EditValue::Num(x) = v {
                if *x > 0.0 {
                    self.beta = *x;
                    set_last_beta(*x);
                }
            }
        } else if n == 2 {
            if let EditValue::Bool(on) = v {
                let gf = if !*on {
                    global_flags() | FLAG_HIDE_BULK
                } else {
                    global_flags() & !(FLAG_HIDE_BULK | FLAG_DIGITAL)
                };
                set_global_flags(gf);
                new_dialog = true;
            }
        } else if n == 3 {
            if let EditValue::Bool(on) = v {
                if *on {
                    self.b.flags |= FLAG_FLIP;
                } else {
                    self.b.flags &= !FLAG_FLIP;
                }
            }
        } else if n == 4 && !self.show_bulk() {
            if let EditValue::Bool(on) = v {
                let gf = if *on {
                    global_flags() | FLAG_DIGITAL
                } else {
                    global_flags() & !FLAG_DIGITAL
                };
                set_global_flags(gf);
            }
        } else if n == 4 {
            if let EditValue::Bool(on) = v {
                if *on {
                    self.b.flags |= FLAG_BODY_DIODE;
                } else {
                    self.b.flags &= !FLAG_BODY_DIODE;
                }
                new_dialog = true;
            }
        } else if n == 5 {
            if let EditValue::Bool(on) = v {
                if *on {
                    self.b.flags |= FLAG_BODY_TERMINAL;
                } else {
                    self.b.flags &= !FLAG_BODY_TERMINAL;
                }
            }
        }
        // body terminal might have been added/removed
        self.b.alloc_nodes(self.post_count());
        self.set_points();
        new_dialog
    }
}
