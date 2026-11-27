//! DarlingtonElm + NDarlingtonElm/PDarlingtonElm, port of DarlingtonElm.java.
//! Composite of two TransistorElms: t1 base=nodes[0] collector=nodes[1]
//! emitter=nodes[3], t2 base=nodes[3] collector=nodes[1] emitter=nodes[2]
//! (Java modelString "NTransistorElm 1 2 4\rNTransistorElm 4 2 3").

use super::models::ModelRegistry;
use super::transistor::TransistorElm;
use super::{calc_arrow, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, interp_point_off, sign, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

// Java CompositeElm.FLAG_ESCAPE: sub-element dumps are escaped tokens
pub const FLAG_ESCAPE: u32 = 1;

pub struct DarlingtonElm {
    pub b: ElmBase,
    pub pnp: i32, // 1 = NPN, -1 = PNP
    pub t1: TransistorElm,
    pub t2: TransistorElm,
    rect_poly: Vec<Pt>,
    arrow_poly: Vec<Pt>,
    coll: [Pt; 2],
    coll2: [Pt; 2],
    emit: [Pt; 2],
    base_pt: Pt,
    curcount_c: f64,
    curcount_e: f64,
    curcount_b: f64,
}

impl DarlingtonElm {
    pub fn new(x: i32, y: i32, pnp_flag: bool, models: &mut ModelRegistry) -> Self {
        let pnp = if pnp_flag { -1 } else { 1 };
        let mut t1 = TransistorElm::new(0, 0, pnp_flag, models);
        let mut t2 = TransistorElm::new(0, 0, pnp_flag, models);
        // Java: ((TransistorElm) compElmList.get(i)).pnp = pnp
        t1.pnp = pnp;
        t2.pnp = pnp;
        let mut b = ElmBase::new(x, y, FLAG_ESCAPE, 4);
        b.no_diagonal = true;
        DarlingtonElm {
            b,
            pnp,
            t1,
            t2,
            rect_poly: Vec::new(),
            arrow_poly: Vec::new(),
            coll: [Pt::new(0, 0); 2],
            coll2: [Pt::new(0, 0); 2],
            emit: [Pt::new(0, 0); 2],
            base_pt: Pt::new(0, 0),
            curcount_c: 0.0,
            curcount_e: 0.0,
            curcount_b: 0.0,
        }
    }

    // one sub-element dump token (escaped sub-dump of a TransistorElm)
    fn load_sub(
        toks: &mut crate::dump::Toks,
        escaped: bool,
        models: &mut ModelRegistry,
    ) -> TransistorElm {
        let tok = toks.next_str().unwrap_or("");
        let s = if escaped {
            crate::dump::unescape(tok)
        } else {
            // old dumps used '_' instead of spaces
            tok.replace('_', " ")
        };
        let mut sub = crate::dump::Toks::new(&s);
        let subflags = sub.next_i32().unwrap_or(0) as u32;
        TransistorElm::from_dump(0, 0, 0, 0, subflags, &mut sub, models)
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
        models: &mut ModelRegistry,
    ) -> Self {
        let escaped = f & FLAG_ESCAPE != 0;
        let t1 = DarlingtonElm::load_sub(toks, escaped, models);
        let t2 = DarlingtonElm::load_sub(toks, escaped, models);
        let pnp = toks.next_i32().unwrap_or(1);
        let mut b = ElmBase::from_dump(x, y, x2, y2, f | FLAG_ESCAPE, 4);
        b.no_diagonal = true;
        DarlingtonElm {
            b,
            pnp,
            t1,
            t2,
            rect_poly: Vec::new(),
            arrow_poly: Vec::new(),
            coll: [Pt::new(0, 0); 2],
            coll2: [Pt::new(0, 0); 2],
            emit: [Pt::new(0, 0); 2],
            base_pt: Pt::new(0, 0),
            curcount_c: 0.0,
            curcount_e: 0.0,
            curcount_b: 0.0,
        }
    }
}

impl CircuitElm for DarlingtonElm {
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
            ElmKind::PDarlington
        } else {
            ElmKind::NDarlington
        }
    }
    fn dump_type(&self) -> u32 {
        400
    }
    fn default_flags(&self) -> u32 {
        FLAG_ESCAPE
    }
    // Java CompositeElm.loadComposite always sets FLAG_ESCAPE
    fn dump_flags(&self) -> u32 {
        self.b.flags | FLAG_ESCAPE
    }
    fn dump_extra(&self) -> String {
        // Java CompositeElm.dumpElements: per subelement, the element dump
        // with the "t 0 0 0 0 " prefix removed, escape()d
        let t1s = format!("{} {}", self.t1.b.flags, self.t1.dump_extra());
        let t2s = format!("{} {}", self.t2.b.flags, self.t2.dump_extra());
        format!(
            "{} {} {}",
            crate::dump::escape(&t1s),
            crate::dump::escape(&t2s),
            self.pnp
        )
    }
    fn dump_model(&mut self, _models: &mut ModelRegistry) -> Option<String> {
        // Java CompositeElm does not dump sub-models; do it here so custom
        // transistor models survive a round trip
        let mut parts = Vec::new();
        if !self.t1.model.built_in && !self.t1.model.dumped {
            parts.push(self.t1.model.dump());
        }
        if !self.t2.model.built_in && !self.t2.model.dumped {
            parts.push(self.t2.model.dump());
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("\n"))
        }
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        3
    }
    fn internal_node_count(&self) -> usize {
        1
    }
    fn connection_node_count(&self) -> usize {
        4
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        true
    }

    fn update_models(&mut self) {
        self.t1.update_models();
        self.t2.update_models();
    }

    fn reset(&mut self) {
        self.t1.reset();
        self.t2.reset();
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
        self.curcount_c = 0.0;
        self.curcount_e = 0.0;
        self.curcount_b = 0.0;
    }

    // Java CompositeElm.setNode / setNodeVoltage propagate through the
    // composite node links
    fn set_node(&mut self, p: usize, n: usize) {
        self.b.nodes[p] = n;
        match p {
            0 => self.t1.b.nodes[0] = n,
            1 => {
                self.t1.b.nodes[1] = n;
                self.t2.b.nodes[1] = n;
            }
            2 => self.t2.b.nodes[2] = n,
            _ => {
                self.t1.b.nodes[2] = n;
                self.t2.b.nodes[0] = n;
            }
        }
    }
    fn set_node_voltage(&mut self, n: usize, c: f64) {
        self.b.volts[n] = c;
        match n {
            0 => self.t1.set_node_voltage(0, c),
            1 => {
                self.t1.set_node_voltage(1, c);
                self.t2.set_node_voltage(1, c);
            }
            2 => self.t2.set_node_voltage(2, c),
            _ => {
                self.t1.set_node_voltage(2, c);
                self.t2.set_node_voltage(0, c);
            }
        }
        self.b.volts[n] = c;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.t1.stamp(cx);
        self.t2.stamp(cx);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.t1.do_step(cx);
        self.t2.do_step(cx);
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        self.t1.step_finished(cx);
        self.t2.step_finished(cx);
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        match n {
            0 => self.t1.get_current_into_node(0),
            1 => self.t1.get_current_into_node(1) + self.t2.get_current_into_node(1),
            2 => self.t2.get_current_into_node(2),
            _ => self.t1.get_current_into_node(2) + self.t2.get_current_into_node(0),
        }
    }

    fn get_power(&self) -> f64 {
        self.t1.get_power() + self.t2.get_power()
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let hs = 16.0;
        let hs2 = hs * self.b.dsign as f64 * self.pnp as f64;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        // calc collector, emitter posts
        (self.coll[0], self.emit[0]) = interp_point2(p1, p2, 1.0, hs2);
        self.coll2[0] = interp_point_off(
            p1,
            p2,
            1.0,
            hs2 - 5.0 * self.b.dsign as f64 * self.pnp as f64,
        );
        // calc rectangle edges
        let (r0, r1) = interp_point2(p1, p2, 1.0 - 16.0 / dn, hs);
        let (r2, r3) = interp_point2(p1, p2, 1.0 - 13.0 / dn, hs);
        // calc points where collector/emitter leads contact rectangle
        (self.coll[1], self.emit[1]) = interp_point2(
            p1,
            p2,
            1.0 - 13.0 / dn,
            6.0 * self.b.dsign as f64 * self.pnp as f64,
        );
        self.coll2[1] = interp_point_off(
            p1,
            p2,
            1.0 - 13.0 / dn,
            self.b.dsign as f64 * self.pnp as f64,
        );
        // calc point where base lead contacts rectangle
        self.base_pt = interp_point(p1, p2, 1.0 - 16.0 / dn);
        self.rect_poly = vec![r0, r2, r3, r1];
        self.arrow_poly = if self.pnp == 1 {
            calc_arrow(self.emit[1], self.emit[0], 8.0, 4.0)
        } else {
            let pt = interp_point_off(
                p1,
                p2,
                1.0 - 11.0 / dn,
                -5.0 * self.b.dsign as f64 * self.pnp as f64,
            );
            calc_arrow(self.emit[0], pt, 8.0, 4.0)
        };
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 1 {
            self.coll[0]
        } else {
            self.emit[0]
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 16.0);
        self.set_power_color(g);
        let v = [self.b.volts[0], self.b.volts[1], self.b.volts[2]];
        // draw collector
        self.set_voltage_color(g, v[1]);
        draw_thick_line(g, self.coll[0], self.coll[1]);
        draw_thick_line(g, self.coll2[0], self.coll2[1]);
        draw_thick_line(g, self.coll[0], self.coll2[0]);
        // draw emitter
        self.set_voltage_color(g, v[2]);
        draw_thick_line(g, self.emit[0], self.emit[1]);
        // draw arrow
        g.g.set_color(Color::LIGHT_GRAY);
        let ap = self.arrow_poly.clone();
        g.g.fill_polygon(&ap);
        // draw base
        self.set_voltage_color(g, v[0]);
        if g.show_power {
            g.g.set_color(Color::GRAY);
        }
        draw_thick_line(g, p1, self.base_pt);
        // draw dots
        self.curcount_b =
            self.update_dot_count_cur(g, self.get_current_into_node(0), self.curcount_b);
        self.draw_dots(g, self.base_pt, p1, self.curcount_b);
        self.curcount_c =
            self.update_dot_count_cur(g, self.get_current_into_node(1), self.curcount_c);
        self.draw_dots(g, self.coll[1], self.coll[0], self.curcount_c);
        self.curcount_e =
            self.update_dot_count_cur(g, self.get_current_into_node(2), self.curcount_e);
        self.draw_dots(g, self.emit[1], self.emit[0], self.curcount_e);
        // draw base rectangle
        self.set_voltage_color(g, v[0]);
        self.set_power_color(g);
        let rp = self.rect_poly.clone();
        g.g.fill_polygon(&rp);

        if (self.needs_highlight() || g.drag_elm_active) && self.b.dy == 0 {
            g.g.set_color(g.white_color());
            let ds = sign(self.b.dx);
            let sz = g.font_size;
            g.g.text(
                "B",
                (self.base_pt.x - 10 * ds) as f64,
                (self.base_pt.y - 5) as f64,
                sz,
            );
            g.g.text(
                "C",
                (self.coll[0].x - 3 + 9 * ds) as f64,
                (self.coll[0].y + 4) as f64,
                sz,
            );
            g.g.text(
                "E",
                (self.emit[0].x - 3 + 9 * ds) as f64,
                (self.emit[0].y + 4) as f64,
                sz,
            );
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(format!(
            "darlington pair ({})",
            if self.pnp == -1 { "PNP" } else { "NPN" }
        ));
        let v = &self.b.volts;
        let vbc = v[0] - v[1];
        let vbe = v[0] - v[2];
        let vce = v[1] - v[2];
        arr.push(format!(
            "Ic = {}",
            get_current_text(-self.get_current_into_node(1))
        ));
        arr.push(format!(
            "Ib = {}",
            get_current_text(-self.get_current_into_node(0))
        ));
        arr.push(format!("Vbe = {}", get_voltage_text(vbe)));
        arr.push(format!("Vbc = {}", get_voltage_text(vbc)));
        arr.push(format!("Vce = {}", get_voltage_text(vce)));
    }
}

// NDarlingtonElm/PDarlingtonElm: thin wrappers that only change kind() and
// construction.
macro_rules! darlington_wrapper {
    ($name:ident, $kind:expr, $pnp:expr) => {
        pub struct $name(pub DarlingtonElm);

        impl $name {
            pub fn new(x: i32, y: i32, models: &mut ModelRegistry) -> Self {
                $name(DarlingtonElm::new(x, y, $pnp, models))
            }
            pub fn from_dump(
                x: i32,
                y: i32,
                x2: i32,
                y2: i32,
                f: u32,
                toks: &mut crate::dump::Toks,
                models: &mut ModelRegistry,
            ) -> Self {
                $name(DarlingtonElm::from_dump(x, y, x2, y2, f, toks, models))
            }
        }

        impl CircuitElm for $name {
            fn base(&self) -> &ElmBase {
                self.0.base()
            }
            fn base_mut(&mut self) -> &mut ElmBase {
                self.0.base_mut()
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
            fn kind(&self) -> ElmKind {
                $kind
            }
            fn dump_type(&self) -> u32 {
                self.0.dump_type()
            }
            fn dump_extra(&self) -> String {
                self.0.dump_extra()
            }
            fn default_flags(&self) -> u32 {
                self.0.default_flags()
            }
            fn dump_flags(&self) -> u32 {
                self.0.dump_flags()
            }
            fn non_linear(&self) -> bool {
                self.0.non_linear()
            }
            fn post_count(&self) -> usize {
                self.0.post_count()
            }
            fn internal_node_count(&self) -> usize {
                self.0.internal_node_count()
            }
            fn voltage_source_count(&self) -> usize {
                self.0.voltage_source_count()
            }
            fn set_voltage_source(&mut self, n: usize, v: usize) {
                self.0.set_voltage_source(n, v)
            }
            fn set_node(&mut self, p: usize, n: usize) {
                self.0.set_node(p, n)
            }
            fn get_connection(&self, n1: usize, n2: usize) -> bool {
                self.0.get_connection(n1, n2)
            }
            fn connection_node_count(&self) -> usize {
                self.0.connection_node_count()
            }
            fn connection_node(&self, n: usize) -> usize {
                self.0.connection_node(n)
            }
            fn has_ground_connection(&self, n: usize) -> bool {
                self.0.has_ground_connection(n)
            }
            fn is_wire(&self) -> bool {
                self.0.is_wire()
            }
            fn is_graphic(&self) -> bool {
                self.0.is_graphic()
            }
            fn stamp(&mut self, cx: &mut Cx) {
                self.0.stamp(cx)
            }
            fn start_iteration(&mut self, cx: &mut Cx) {
                self.0.start_iteration(cx)
            }
            fn do_step(&mut self, cx: &mut Cx) {
                self.0.do_step(cx)
            }
            fn step_finished(&mut self, cx: &mut Cx) {
                self.0.step_finished(cx)
            }
            fn set_current(&mut self, vn: usize, c: f64) {
                self.0.set_current(vn, c)
            }
            fn get_current(&self) -> f64 {
                self.0.get_current()
            }
            fn calculate_current(&mut self) {
                self.0.calculate_current()
            }
            fn set_node_voltage(&mut self, n: usize, v: f64) {
                self.0.set_node_voltage(n, v)
            }
            fn get_voltage_diff(&self) -> f64 {
                self.0.get_voltage_diff()
            }
            fn get_power(&self) -> f64 {
                self.0.get_power()
            }
            fn get_current_into_node(&self, n: usize) -> f64 {
                self.0.get_current_into_node(n)
            }
            fn reset(&mut self) {
                self.0.reset()
            }
            fn update_models(&mut self) {
                self.0.update_models()
            }
            fn set_broken(&mut self, b: bool) {
                self.0.set_broken(b)
            }
            fn shorted(&mut self) {
                self.0.shorted()
            }
            fn get_post(&self, n: usize) -> Pt {
                self.0.get_post(n)
            }
            fn get_node_at_point(&self, xp: i32, yp: i32) -> usize {
                self.0.get_node_at_point(xp, yp)
            }
            fn set_points(&mut self) {
                self.0.set_points()
            }
            fn draw(&mut self, g: &mut DrawCtx) {
                self.0.draw(g)
            }
            fn get_info(&self, arr: &mut Vec<String>) {
                self.0.get_info(arr)
            }
            fn get_scope_text(&self) -> String {
                self.0.get_scope_text()
            }
            fn get_scope_value(&self, x: usize) -> f64 {
                self.0.get_scope_value(x)
            }
            fn get_scope_units(&self, x: usize) -> usize {
                self.0.get_scope_units(x)
            }
            fn can_view_in_scope(&self) -> bool {
                self.0.can_view_in_scope()
            }
            fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
                self.0.get_edit_info(n)
            }
            fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
                self.0.set_edit_value(n, v)
            }
            fn dump_model(
                &mut self,
                models: &mut crate::elm::models::ModelRegistry,
            ) -> Option<String> {
                self.0.dump_model(models)
            }
        }
    };
}

darlington_wrapper!(NDarlingtonElm, ElmKind::NDarlington, false);
darlington_wrapper!(PDarlingtonElm, ElmKind::PDarlington, true);
