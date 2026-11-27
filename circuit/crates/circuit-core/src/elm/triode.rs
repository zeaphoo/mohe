//! TriodeElm, port of TriodeElm.java (vacuum tube: plate/grid/cathode).

use super::{draw_thick_circle, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, interp_point_off, Pt};
use crate::unitfmt::get_voltage_text;

const GRID_CURRENT_R: f64 = 6000.0;

// node indices (Java gridN/cathN/plateN)
const PLATE_N: usize = 0;
const GRID_N: usize = 1;
const CATH_N: usize = 2;

pub struct TriodeElm {
    pub b: ElmBase,
    pub mu: f64,
    pub kg1: f64,
    curcountp: f64,
    curcountc: f64,
    curcountg: f64,
    pub currentp: f64,
    pub currentg: f64,
    pub currentc: f64,
    lastv0: f64,
    lastv1: f64,
    lastv2: f64,
    plate: [Pt; 4],
    grid: [Pt; 8],
    cath: [Pt; 4],
    midgrid: Pt,
    midcath: Pt,
    circler: f64,
}

impl TriodeElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut b = ElmBase::new(x, y, 0, 3);
        b.no_diagonal = true;
        TriodeElm::blank(b)
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let mut e = TriodeElm::new(x, y);
        e.mu = toks.next_f64().unwrap_or(93.0);
        e.kg1 = toks.next_f64().unwrap_or(680.0);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 3);
        e.b.no_diagonal = true;
        e.set_points();
        e
    }

    fn blank(b: ElmBase) -> Self {
        TriodeElm {
            b,
            mu: 93.0,
            kg1: 680.0,
            curcountp: 0.0,
            curcountc: 0.0,
            curcountg: 0.0,
            currentp: 0.0,
            currentg: 0.0,
            currentc: 0.0,
            lastv0: 0.0,
            lastv1: 0.0,
            lastv2: 0.0,
            plate: [Pt::new(0, 0); 4],
            grid: [Pt::new(0, 0); 8],
            cath: [Pt::new(0, 0); 4],
            midgrid: Pt::new(0, 0),
            midcath: Pt::new(0, 0),
            circler: 24.0,
        }
    }
}

impl CircuitElm for TriodeElm {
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
        ElmKind::Triode
    }
    fn dump_type(&self) -> u32 {
        173
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!("{} {}", fmt_f64(self.mu), fmt_f64(self.kg1))
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        3
    }
    // grid not connected to other terminals
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        !(n1 == 1 || n2 == 1)
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[PLATE_N] - self.b.volts[CATH_N]
    }
    fn get_current(&self) -> f64 {
        self.currentc
    }
    fn get_power(&self) -> f64 {
        (self.b.volts[0] - self.b.volts[2]) * self.currentc
            + (self.b.volts[GRID_N] - self.b.volts[CATH_N]) * self.currentg
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 2 {
            self.currentc
        } else if n == 0 {
            -self.currentp
        } else {
            -self.currentg
        }
    }
    fn can_view_in_scope(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.b.volts[0] = 0.0;
        self.b.volts[1] = 0.0;
        self.b.volts[2] = 0.0;
        self.b.cur_count = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        cx.stamp_non_linear(self.b.nodes[0]);
        cx.stamp_non_linear(self.b.nodes[1]);
        cx.stamp_non_linear(self.b.nodes[2]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let mut vs = [self.b.volts[0], self.b.volts[1], self.b.volts[2]];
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
        let vgk = vs[GRID_N] - vs[CATH_N];
        let vpk = vs[PLATE_N] - vs[CATH_N];
        if (self.lastv0 - vs[0]).abs() > 0.01
            || (self.lastv1 - vs[1]).abs() > 0.01
            || (self.lastv2 - vs[2]).abs() > 0.01
        {
            cx.converged = false;
        }
        self.lastv0 = vs[0];
        self.lastv1 = vs[1];
        self.lastv2 = vs[2];
        let ids;
        let mut gm = 0.0;
        let gds;
        let ival = vgk + vpk / self.mu;
        self.currentg = 0.0;
        let (ng, nc, np) = (
            self.b.nodes[GRID_N],
            self.b.nodes[CATH_N],
            self.b.nodes[PLATE_N],
        );
        if vgk > 0.01 {
            cx.stamp_resistor(ng, nc, GRID_CURRENT_R);
            self.currentg = vgk / GRID_CURRENT_R;
        } else {
            // avoid singular matrix
            cx.stamp_resistor(ng, nc, 1e8);
        }
        if ival < 0.0 {
            // should be all zero, but that causes a singular matrix,
            // so instead we treat it as a large resistor
            gds = 1e-8;
            ids = vpk * gds;
        } else {
            ids = ival.powf(1.5) / self.kg1;
            let q = 1.5 * ival.sqrt() / self.kg1;
            // gm = dids/dgk; Gds = dids/dpk
            gds = q;
            gm = q / self.mu;
        }
        self.currentp = ids;
        self.currentc = ids + self.currentg;
        let rs = -ids + gds * vpk + gm * vgk;
        cx.stamp_matrix(np, np, gds);
        cx.stamp_matrix(np, nc, -gds - gm);
        cx.stamp_matrix(np, ng, gm);
        cx.stamp_matrix(nc, np, -gds);
        cx.stamp_matrix(nc, nc, gds + gm);
        cx.stamp_matrix(nc, ng, -gm);
        cx.stamp_right_side(np, rs);
        cx.stamp_right_side(nc, -rs);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        self.grid[0] = p1;
        let nearw = 8.0;
        self.plate[1] = interp_point_off(p1, p2, 1.0, nearw);
        let farw = 32.0;
        self.plate[0] = interp_point_off(p1, p2, 1.0, farw);
        let platew = 18.0;
        (self.plate[2], self.plate[3]) = interp_point2(p2, self.plate[1], 1.0, platew);

        self.circler = 24.0;
        self.grid[1] = interp_point(p1, p2, (dn - self.circler) / dn);
        for i in 0..3usize {
            self.grid[2 + i * 2] = interp_point(self.grid[1], p2, (i * 3 + 1) as f64 / 4.5);
            self.grid[3 + i * 2] = interp_point(self.grid[1], p2, (i * 3 + 2) as f64 / 4.5);
        }
        self.midgrid = p2;

        let cathw = 16.0;
        self.midcath = interp_point_off(p1, p2, 1.0, -nearw);
        (self.cath[1], self.cath[2]) = interp_point2(p2, self.plate[1], -1.0, cathw);
        self.cath[3] = interp_point_off(p2, self.plate[1], -1.2, -cathw);
        self.cath[0] = interp_point_off(p2, self.plate[1], -farw / nearw, cathw);
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.plate[0]
        } else if n == 1 {
            self.grid[0]
        } else {
            self.cath[0]
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        g.g.set_color(Color::GRAY);
        draw_thick_circle(g, self.b.point2.x, self.b.point2.y, self.circler);
        self.b.set_bbox_w(self.b.point1, self.plate[0], 16.0);
        let cr = self.circler as i32;
        self.b.adjust_bbox(
            self.cath[0].x,
            self.cath[1].y,
            self.b.point2.x + cr,
            self.b.point2.y + cr,
        );
        // draw plate
        self.set_voltage_color(g, self.b.volts[0]);
        self.set_power_color_w(g, self.currentp * (self.b.volts[0] - self.b.volts[2]));
        draw_thick_line(g, self.plate[0], self.plate[1]);
        draw_thick_line(g, self.plate[2], self.plate[3]);
        // draw grid
        self.set_voltage_color(g, self.b.volts[1]);
        self.set_power_color_w(g, self.currentg * (self.b.volts[1] - self.b.volts[2]));
        for i in (0..8).step_by(2) {
            draw_thick_line(g, self.grid[i], self.grid[i + 1]);
        }
        // draw cathode
        self.set_voltage_color(g, self.b.volts[2]);
        self.set_power_color_w(g, 0.0);
        for i in 0..3 {
            draw_thick_line(g, self.cath[i], self.cath[i + 1]);
        }
        // draw dots
        if !g.drag_elm_active {
            self.curcountp = self.update_dot_count_cur(g, self.currentp, self.curcountp);
            self.curcountc = self.update_dot_count_cur(g, self.currentc, self.curcountc);
            self.curcountg = self.update_dot_count_cur(g, self.currentg, self.curcountg);
            self.draw_dots(g, self.plate[0], self.midgrid, self.curcountp);
            self.draw_dots(g, self.midgrid, self.midcath, self.curcountc);
            self.draw_dots(g, self.midcath, self.cath[1], self.curcountc + 8.0);
            self.draw_dots(g, self.cath[1], self.cath[0], self.curcountc + 8.0);
            self.draw_dots(g, self.b.point1, self.midgrid, self.curcountg);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("triode".to_string());
        let vac = self.b.volts[PLATE_N] - self.b.volts[CATH_N];
        let vgc = self.b.volts[GRID_N] - self.b.volts[CATH_N];
        let vag = self.b.volts[PLATE_N] - self.b.volts[GRID_N];
        arr.push(format!("Vac = {}", get_voltage_text(vac)));
        arr.push(format!("Vgc = {}", get_voltage_text(vgc)));
        arr.push(format!("Vag = {}", get_voltage_text(vag)));
        arr.push(format!(
            "Ic = {}",
            super::get_unit_text(self.currentc, "A")
        ));
        arr.push(format!(
            "Ig = {}",
            super::get_unit_text(self.currentg, "A")
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::value("mu", self.mu))
        } else if n == 1 {
            Some(EditInfo::value("kg1", self.kg1))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                if *x > 0.0 {
                    self.mu = *x;
                }
            }
        } else if n == 1 {
            if let EditValue::Num(x) = v {
                if *x > 0.0 {
                    self.kg1 = *x;
                }
            }
        }
        false
    }
}
