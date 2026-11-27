//! Controlled sources: VCCSElm (213), VCVSElm (212), CCVSElm (214),
//! CCCSElm (215), ports of VCCSElm.java / VCVSElm.java / CCVSElm.java /
//! CCCSElm.java. Subclasses wrap VCCSElm like in Java (VCVS/CCVS/CCCS
//! extend VCCS).

use std::any::Any;

use super::chip::{chip_drag, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::expr::{parse_expr, Expr, ExprState};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{escape, unescape};
use crate::geom::{Grid, Pt};
use crate::unitfmt::get_current_text;

// CCVS/CCCS FLAG_SPICE
pub const FLAG_SPICE: u32 = 2;

// Java VoltageElm reference kept by spice-style CCVS/CCCS (setParentList);
// the integrator fills volt_source and updates `current` each step.
#[derive(Clone, Copy, Debug)]
pub struct SpiceSourceLink {
    pub volt_source: usize,
    pub current: f64,
}

pub struct VCCSElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    pub input_count: usize,
    pub expr: Option<Expr>,
    pub expr_state: ExprState,
    pub expr_string: String,
    pub broken: bool,
    pub last_volts: Vec<f64>,
}

fn sign(a: f64, b: f64) -> f64 {
    if a > 0.0 {
        b
    } else {
        -b
    }
}

impl VCCSElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = VCCSElm {
            b: ElmBase::new(x, y, 0, 4),
            chip: ChipElm::new(),
            input_count: 2,
            expr: None,
            expr_state: ExprState::new(),
            expr_string: ".1*(a-b)".to_string(),
            broken: false,
            last_volts: Vec::new(),
        };
        e.parse_expr();
        e.chip.set_size(2);
        e.setup_pins();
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
        let mut e = VCCSElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, e.post_count());
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e.input_count = toks.next_i32().unwrap_or(2) as usize;
        e.expr_string = unescape(toks.next_str().unwrap_or(".1*(a-b)"));
        e.parse_expr();
        e.setup_pins();
        e
    }

    // Java VCCSElm.setupPins (overridden by subclasses)
    pub fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = if self.input_count > 2 { self.input_count as i32 } else { 2 };
        let mut pins = Vec::with_capacity(self.input_count + 2);
        for i in 0..self.input_count {
            let name = ((b'A' + i as u8) as char).to_string();
            pins.push(ChipPin::new(i as i32, SIDE_W, &name));
        }
        pins.push(ChipPin::new(0, SIDE_E, "C+"));
        pins.push(ChipPin::new(1, SIDE_E, "C-"));
        self.chip.pins = pins;
        self.last_volts = vec![0.0; self.input_count];
        self.expr_state = ExprState::new();
        let n = self.input_count + 2;
        self.b.alloc_nodes(n);
    }

    // Java parseExpr: ExprParser always returns an expr; the Rust parser can
    // fail, in which case we keep the previous expression
    pub fn parse_expr(&mut self) {
        if let Ok(e) = parse_expr(&self.expr_string) {
            self.expr = Some(e);
        }
    }

    // Java getConvergeLimit: be more lenient over time
    pub fn converge_limit(&self, cx: &Cx) -> f64 {
        if cx.sub_iterations < 10 {
            0.001
        } else if cx.sub_iterations < 200 {
            0.01
        } else {
            0.1
        }
    }

    pub fn dump_extra_vccs(&self) -> String {
        format!("{} {}", self.input_count, escape(&self.expr_string))
    }

    // Java VCCSElm.doStep
    pub fn do_step_vccs(&mut self, cx: &mut Cx) {
        let ic = self.input_count;
        // no current path?  give up
        if self.broken {
            self.chip.pins[ic].current = 0.0;
            self.chip.pins[ic + 1].current = 0.0;
            // avoid singular matrix errors
            cx.stamp_resistor(self.b.nodes[ic], self.b.nodes[ic + 1], 1e8);
            return;
        }
        // converged yet?
        let converge_limit = self.converge_limit(cx);
        for i in 0..ic {
            if (self.b.volts[i] - self.last_volts[i]).abs() > converge_limit {
                cx.converged = false;
            }
        }
        if let Some(expr) = &self.expr {
            // calculate output
            for i in 0..ic {
                self.expr_state.values[i] = self.b.volts[i];
            }
            self.expr_state.t = cx.t;
            let v0 = -expr.eval(&self.expr_state);
            let mut rs = v0;
            // calculate and stamp output derivatives
            for i in 0..ic {
                let mut dv = self.b.volts[i] - self.last_volts[i];
                if dv.abs() < 1e-6 {
                    dv = 1e-6;
                }
                self.expr_state.values[i] = self.b.volts[i];
                let v = -expr.eval(&self.expr_state);
                self.expr_state.values[i] = self.b.volts[i] - dv;
                let v2 = -expr.eval(&self.expr_state);
                let mut dx = (v - v2) / dv;
                if dx.abs() < 1e-6 {
                    dx = sign(dx, 1e-6);
                }
                cx.stamp_vc_current_source(
                    self.b.nodes[ic],
                    self.b.nodes[ic + 1],
                    self.b.nodes[i],
                    0,
                    dx,
                );
                // adjust right side
                rs -= dx * self.b.volts[i];
                self.expr_state.values[i] = self.b.volts[i];
            }
            cx.stamp_current_source(self.b.nodes[ic], self.b.nodes[ic + 1], rs);
            self.chip.pins[ic].current = -v0;
            self.chip.pins[ic + 1].current = v0;
        }
        for i in 0..ic {
            self.last_volts[i] = self.b.volts[i];
        }
    }

    pub fn get_vccs_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => {
                let mut ei = EditInfo::text("Output Function", self.expr_string.clone());
                ei.no_sliders = true;
                Some(ei)
            }
            1 => Some(EditInfo::value("# of Inputs", self.input_count as f64)),
            _ => None,
        }
    }

    // returns true if handled
    pub fn set_vccs_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Text(t) = v {
                    self.expr_string = t.clone();
                    self.parse_expr();
                }
                true
            }
            1 => {
                if let EditValue::Num(x) = v {
                    if *x < 0.0 || *x > 8.0 {
                        return true;
                    }
                    self.input_count = *x as usize;
                    self.setup_pins();
                    self.set_points();
                }
                true
            }
            _ => false,
        }
    }

    pub fn draw_vccs(&mut self, g: &mut DrawCtx) {
        let volts = self.b.volts.clone();
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &volts, hl);
        self.draw_posts(g);
    }

    pub fn chip_points(&mut self) {
        self.b.set_points_inner();
        self.chip.set_points(&mut self.b);
    }
}

impl CircuitElm for VCCSElm {
    fn base(&self) -> &ElmBase {
        &self.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Vccs
    }
    fn dump_type(&self) -> u32 {
        213
    }
    fn dump_extra(&self) -> String {
        self.dump_extra_vccs()
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        self.input_count + 2
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        // Java comparePair(inputCount, inputCount+1, n1, n2)
        let (a, b2) = (self.input_count, self.input_count + 1);
        (n1 == a && n2 == b2) || (n1 == b2 && n2 == a)
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        false
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.chip.pins[n].current
    }
    fn set_broken(&mut self, b: bool) {
        self.broken = b;
    }

    fn reset(&mut self) {
        self.chip.reset(&mut self.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let ic = self.input_count;
        cx.stamp_non_linear(self.b.nodes[ic]);
        cx.stamp_non_linear(self.b.nodes[ic + 1]);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.do_step_vccs(cx);
    }

    fn set_points(&mut self) {
        self.chip_points();
    }
    fn get_post(&self, n: usize) -> Pt {
        self.chip.get_post(n)
    }
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.b, xx, yy, grid);
        self.set_points();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.draw_vccs(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.chip.get_info("VCCS", &self.b.volts, arr);
        arr.push(format!(
            "I = {}",
            get_current_text(self.chip.pins[self.input_count].current)
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.get_vccs_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.set_vccs_edit_value(n, v);
        false
    }
}

// ---- VCVSElm (212) ----

pub struct VCVSElm {
    pub vccs: VCCSElm,
}

impl VCVSElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = VCVSElm {
            vccs: VCCSElm::new(x, y),
        };
        // Java quirk: exprString replaced WITHOUT parseExpr, so the parsed
        // expr still evaluates the VCCS default until edited or re-loaded
        e.vccs.expr_string = "2*(a-b)".to_string();
        e.setup_pins();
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
        let mut e = VCVSElm {
            vccs: VCCSElm::from_dump(x, y, x2, y2, f, toks),
        };
        e.setup_pins();
        e
    }

    // Java VCVSElm.setupPins
    fn setup_pins(&mut self) {
        let ic = self.vccs.input_count;
        self.vccs.chip.size_x = 2;
        self.vccs.chip.size_y = if ic > 2 { ic as i32 } else { 2 };
        let mut pins = Vec::with_capacity(ic + 2);
        for i in 0..ic {
            let name = ((b'A' + i as u8) as char).to_string();
            pins.push(ChipPin::new(i as i32, SIDE_W, &name));
        }
        let mut vp = ChipPin::new(0, SIDE_E, "V+");
        vp.output = true;
        pins.push(vp);
        pins.push(ChipPin::new(1, SIDE_E, "V-"));
        self.vccs.chip.pins = pins;
        self.vccs.last_volts = vec![0.0; ic];
        self.vccs.expr_state = ExprState::new();
        let n = ic + 2;
        self.vccs.b.alloc_nodes(n);
    }
}

impl CircuitElm for VCVSElm {
    fn base(&self) -> &ElmBase {
        &self.vccs.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.vccs.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Vcvs
    }
    fn dump_type(&self) -> u32 {
        212
    }
    fn dump_extra(&self) -> String {
        self.vccs.dump_extra_vccs()
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        self.vccs.input_count + 2
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        self.vccs.chip.set_voltage_source(n, v);
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        self.vccs.get_connection(n1, n2)
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        false
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.vccs.chip.pins[n].current
    }
    fn set_current(&mut self, vn: usize, c: f64) {
        let ic = self.vccs.input_count;
        if self.vccs.chip.pins[ic].volt_source == vn {
            self.vccs.chip.pins[ic].current = c;
            self.vccs.chip.pins[ic + 1].current = -c;
        }
    }

    fn reset(&mut self) {
        self.vccs.chip.reset(&mut self.vccs.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let ic = self.vccs.input_count;
        let vn = self.vccs.chip.pins[ic].volt_source + cx.node_count;
        cx.stamp_non_linear(vn);
        cx.stamp_voltage_source_var(
            self.vccs.b.nodes[ic + 1],
            self.vccs.b.nodes[ic],
            self.vccs.chip.pins[ic].volt_source,
        );
    }

    // Java VCVSElm.doStep
    fn do_step(&mut self, cx: &mut Cx) {
        let ic = self.vccs.input_count;
        // converged yet?
        let converge_limit = self.vccs.converge_limit(cx);
        for i in 0..ic {
            if (self.vccs.b.volts[i] - self.vccs.last_volts[i]).abs() > converge_limit {
                cx.converged = false;
            }
        }
        let vn = self.vccs.chip.pins[ic].volt_source + cx.node_count;
        if let Some(expr) = &self.vccs.expr {
            // calculate output
            for i in 0..ic {
                self.vccs.expr_state.values[i] = self.vccs.b.volts[i];
            }
            self.vccs.expr_state.t = cx.t;
            let v0 = expr.eval(&self.vccs.expr_state);
            if (self.vccs.b.volts[ic] - self.vccs.b.volts[ic + 1] - v0).abs() > v0.abs() * 0.01
                && cx.sub_iterations < 100
            {
                cx.converged = false;
            }
            let mut rs = v0;
            // calculate and stamp output derivatives
            for i in 0..ic {
                let mut dv = self.vccs.b.volts[i] - self.vccs.last_volts[i];
                if dv.abs() < 1e-6 {
                    dv = 1e-6;
                }
                self.vccs.expr_state.values[i] = self.vccs.b.volts[i];
                let v = expr.eval(&self.vccs.expr_state);
                self.vccs.expr_state.values[i] = self.vccs.b.volts[i] - dv;
                let v2 = expr.eval(&self.vccs.expr_state);
                let mut dx = (v - v2) / dv;
                if dx.abs() < 1e-6 {
                    dx = sign(dx, 1e-6);
                }
                cx.stamp_matrix(vn, self.vccs.b.nodes[i], -dx);
                // adjust right side
                rs -= dx * self.vccs.b.volts[i];
                self.vccs.expr_state.values[i] = self.vccs.b.volts[i];
            }
            cx.stamp_right_side(vn, rs);
        }
        for i in 0..ic {
            self.vccs.last_volts[i] = self.vccs.b.volts[i];
        }
    }

    fn set_points(&mut self) {
        self.vccs.chip_points();
    }
    fn get_post(&self, n: usize) -> Pt {
        self.vccs.chip.get_post(n)
    }
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.vccs.b, xx, yy, grid);
        self.set_points();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.vccs.draw_vccs(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.vccs.chip.get_info("VCVS", &self.vccs.b.volts, arr);
        arr.push(format!(
            "I = {}",
            get_current_text(self.vccs.chip.pins[self.vccs.input_count].current)
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.vccs.get_vccs_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.vccs.set_vccs_edit_value(n, v);
        false
    }
}

// ---- CCVSElm (214) ----

pub struct CCVSElm {
    pub vccs: VCCSElm,
    pub input_pair_count: usize,
    pub last_currents: Vec<f64>,
    pub output_vs: usize,
    // Java voltageSources[] found by setParentList (spice style only)
    pub spice_sources: Vec<Option<SpiceSourceLink>>,
}

impl CCVSElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = CCVSElm {
            vccs: VCCSElm::new(x, y),
            input_pair_count: 0,
            last_currents: Vec::new(),
            output_vs: 0,
            spice_sources: Vec::new(),
        };
        e.vccs.expr_string = "2*a".to_string();
        e.vccs.parse_expr();
        e.setup_pins();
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
        let mut e = CCVSElm {
            vccs: VCCSElm::from_dump(x, y, x2, y2, f, toks),
            input_pair_count: 0,
            last_currents: Vec::new(),
            output_vs: 0,
            spice_sources: Vec::new(),
        };
        e.setup_pins();
        e
    }

    // Java CCVSElm.setupPins
    pub fn setup_pins(&mut self) {
        let ic = self.vccs.input_count;
        self.vccs.chip.size_x = 2;
        self.vccs.chip.size_y = if ic > 2 { ic as i32 } else { 2 };
        self.input_pair_count = ic / 2;
        let mut pins = Vec::with_capacity(ic + 2);
        for i in 0..self.input_pair_count {
            let letter = (b'A' + i as u8) as char;
            pins.push(ChipPin::new((i * 2) as i32, SIDE_W, &format!("{}+", letter)));
            let mut pm = ChipPin::new((i * 2 + 1) as i32, SIDE_W, &format!("{}-", letter));
            pm.output = true;
            pins.push(pm);
        }
        let mut vp = ChipPin::new(0, SIDE_E, "V+");
        vp.output = true;
        pins.push(vp);
        pins.push(ChipPin::new(1, SIDE_E, "V-"));
        self.vccs.chip.pins = pins;
        self.vccs.expr_state = ExprState::new();
        self.last_currents = vec![0.0; self.input_pair_count];
        let n = ic + 2;
        self.vccs.b.alloc_nodes(n);
    }

    pub fn is_spice_style(&self) -> bool {
        self.vccs.b.flags & FLAG_SPICE != 0
    }

    // Java setParentList(elmList): look for voltage sources across our inputs
    // and use them rather than creating our own (spice subcircuit import).
    // candidates: (nodes[0], nodes[1], voltSource) of each VoltageElm.
    pub fn set_parent_list(&mut self, candidates: &[(usize, usize, usize)]) {
        if !self.is_spice_style() {
            return;
        }
        self.spice_sources = vec![None; self.input_pair_count];
        let ic = self.vccs.input_count;
        for i in (0..ic).step_by(2) {
            for &(n0, n1, vs) in candidates {
                if n1 == self.vccs.b.nodes[i] && n0 == self.vccs.b.nodes[i + 1] {
                    self.spice_sources[i / 2] =
                        Some(SpiceSourceLink { volt_source: vs, current: 0.0 });
                }
            }
        }
    }

    // integrator hook: feed the controlling source current each iteration
    pub fn set_spice_current(&mut self, i: usize, cur: f64) {
        if let Some(s) = self.spice_sources.get_mut(i).and_then(|s| s.as_mut()) {
            s.current = cur;
        }
    }

    fn set_current_expr_value(&mut self, n: usize, cur: f64) {
        // set i to current for backward compatibility
        if n == 0 && self.input_pair_count < 9 {
            self.vccs.expr_state.values[8] = cur;
        }
        self.vccs.expr_state.values[n] = cur;
    }
}

impl CircuitElm for CCVSElm {
    fn base(&self) -> &ElmBase {
        &self.vccs.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.vccs.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Ccvs
    }
    fn dump_type(&self) -> u32 {
        214
    }
    fn dump_extra(&self) -> String {
        self.vccs.dump_extra_vccs()
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        self.vccs.input_count + 2
    }
    fn voltage_source_count(&self) -> usize {
        if self.is_spice_style() {
            1
        } else {
            1 + self.input_pair_count
        }
    }
    fn set_voltage_source(&mut self, _j: usize, vs: usize) {
        if self.is_spice_style() {
            self.vccs.chip.pins[self.vccs.input_count].volt_source = vs;
        } else {
            self.vccs.chip.set_voltage_source(_j, vs);
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        n1 / 2 == n2 / 2
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        false
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.vccs.chip.pins[n].current
    }

    // Java CCVSElm.setCurrent (port of the loop variable quirk: after the
    // loop i == inputCount, so the output pin pair is checked)
    fn set_current(&mut self, vn: usize, c: f64) {
        let ic = self.vccs.input_count;
        let mut i = 0usize;
        if !self.is_spice_style() {
            while i != ic {
                if self.vccs.chip.pins[i + 1].volt_source == vn {
                    self.vccs.chip.pins[i].current = -c;
                    self.vccs.chip.pins[i + 1].current = c;
                    return;
                }
                i += 2;
            }
        }
        if self.vccs.chip.pins[i].volt_source == vn {
            self.vccs.chip.pins[i].current = c;
            self.vccs.chip.pins[i + 1].current = -c;
        }
    }

    fn reset(&mut self) {
        self.vccs.chip.reset(&mut self.vccs.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let ic = self.vccs.input_count;
        if self.is_spice_style() {
            for i in (0..ic).step_by(2) {
                if let Some(s) = self.spice_sources.get(i / 2).and_then(|s| *s) {
                    self.vccs.chip.pins[i + 1].volt_source = s.volt_source;
                }
            }
        } else {
            // voltage source (0V) between C+ and C- so we can measure current
            for i in (0..ic).step_by(2) {
                let vn1 = self.vccs.chip.pins[i + 1].volt_source;
                cx.stamp_voltage_source(self.vccs.b.nodes[i], self.vccs.b.nodes[i + 1], vn1, 0.0);
            }
        }
        // voltage source for outputs
        let vn2 = self.vccs.chip.pins[ic].volt_source;
        self.output_vs = vn2;
        cx.stamp_non_linear(vn2 + cx.node_count);
        cx.stamp_voltage_source_var(self.vccs.b.nodes[ic + 1], self.vccs.b.nodes[ic], vn2);
    }

    // Java CCVSElm.doStep
    fn do_step(&mut self, cx: &mut Cx) {
        // converged yet?
        let converge_limit = self.vccs.converge_limit(cx) * 0.1;
        if self.is_spice_style() {
            for i in 0..self.input_pair_count {
                let cur = self
                    .spice_sources
                    .get(i)
                    .and_then(|s| *s)
                    .map(|s| s.current)
                    .unwrap_or(0.0);
                self.vccs.chip.pins[i * 2 + 1].current = cur;
            }
        }
        for i in 0..self.input_pair_count {
            let cur = self.vccs.chip.pins[i * 2 + 1].current;
            if (cur - self.last_currents[i]).abs() > converge_limit {
                cx.converged = false;
            }
        }
        let vno = self.output_vs + cx.node_count;
        let expr_owned = self.vccs.expr.clone();
        if let Some(expr) = expr_owned.as_ref() {
            // calculate output
            for i in 0..self.input_pair_count {
                let cur = self.vccs.chip.pins[i * 2 + 1].current;
                self.set_current_expr_value(i, cur);
            }
            self.vccs.expr_state.t = cx.t;
            let v0 = expr.eval(&self.vccs.expr_state);
            let mut rs = v0;
            for i in 0..self.input_pair_count {
                let cur = self.vccs.chip.pins[i * 2 + 1].current;
                let mut dv = cur - self.last_currents[i];
                let vni = self.vccs.chip.pins[i * 2 + 1].volt_source + cx.node_count;
                if dv.abs() < 1e-6 {
                    dv = 1e-6;
                }
                self.set_current_expr_value(i, cur);
                let v = expr.eval(&self.vccs.expr_state);
                self.set_current_expr_value(i, cur - dv);
                let v2 = expr.eval(&self.vccs.expr_state);
                let mut dx = (v - v2) / dv;
                if dx.abs() < 1e-6 {
                    dx = sign(dx, 1e-6);
                }
                cx.stamp_matrix(vno, vni, -dx);
                // adjust right side
                rs -= dx * cur;
                self.set_current_expr_value(i, cur);
            }
            cx.stamp_right_side(vno, rs);
        }
        for i in 0..self.input_pair_count {
            self.last_currents[i] = self.vccs.chip.pins[i * 2 + 1].current;
        }
    }

    fn set_points(&mut self) {
        self.vccs.chip_points();
    }
    fn get_post(&self, n: usize) -> Pt {
        self.vccs.chip.get_post(n)
    }
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.vccs.b, xx, yy, grid);
        self.set_points();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.vccs.draw_vccs(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.vccs.chip.get_info("CCVS", &self.vccs.b.volts, arr);
        arr.push(format!(
            "I = {}",
            get_current_text(self.vccs.chip.pins[self.vccs.input_count].current)
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.vccs.get_vccs_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 1 {
            if let EditValue::Num(x) = v {
                // make sure number of inputs is even
                if *x < 0.0 || *x > 8.0 || (*x as i64) % 2 == 1 {
                    return false;
                }
                self.vccs.input_count = *x as usize;
                self.setup_pins();
                self.set_points();
            }
        } else {
            self.vccs.set_vccs_edit_value(n, v);
        }
        false
    }
}

// ---- CCCSElm (215) ----

pub struct CCCSElm {
    pub vccs: VCCSElm,
    pub input_pair_count: usize,
    pub last_currents: Vec<f64>,
    // Java voltageSources[] found by setParentList (spice style only)
    pub spice_sources: Vec<Option<SpiceSourceLink>>,
}

impl CCCSElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = CCCSElm {
            vccs: VCCSElm::new(x, y),
            input_pair_count: 0,
            last_currents: Vec::new(),
            spice_sources: Vec::new(),
        };
        e.vccs.expr_string = "2*a".to_string();
        e.vccs.parse_expr();
        e.setup_pins();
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
        let mut e = CCCSElm {
            vccs: VCCSElm::from_dump(x, y, x2, y2, f, toks),
            input_pair_count: 0,
            last_currents: Vec::new(),
            spice_sources: Vec::new(),
        };
        e.setup_pins();
        e
    }

    // Java CCCSElm.setupPins
    pub fn setup_pins(&mut self) {
        let ic = self.vccs.input_count;
        self.vccs.chip.size_x = 2;
        self.vccs.chip.size_y = if ic > 2 { ic as i32 } else { 2 };
        self.input_pair_count = ic / 2;
        let mut pins = Vec::with_capacity(ic + 2);
        for i in 0..self.input_pair_count {
            let letter = (b'A' + i as u8) as char;
            pins.push(ChipPin::new((i * 2) as i32, SIDE_W, &format!("{}+", letter)));
            let mut pm = ChipPin::new((i * 2 + 1) as i32, SIDE_W, &format!("{}-", letter));
            pm.output = true;
            pins.push(pm);
        }
        let mut op = ChipPin::new(0, SIDE_E, "O+");
        op.output = true;
        pins.push(op);
        pins.push(ChipPin::new(1, SIDE_E, "O-"));
        self.vccs.chip.pins = pins;
        self.vccs.expr_state = ExprState::new();
        self.last_currents = vec![0.0; self.input_pair_count];
        let n = ic + 2;
        self.vccs.b.alloc_nodes(n);
    }

    pub fn is_spice_style(&self) -> bool {
        self.vccs.b.flags & FLAG_SPICE != 0
    }

    // Java setParentList(elmList), same as CCVS
    pub fn set_parent_list(&mut self, candidates: &[(usize, usize, usize)]) {
        if !self.is_spice_style() {
            return;
        }
        self.spice_sources = vec![None; self.input_pair_count];
        let ic = self.vccs.input_count;
        for i in (0..ic).step_by(2) {
            for &(n0, n1, vs) in candidates {
                if n1 == self.vccs.b.nodes[i] && n0 == self.vccs.b.nodes[i + 1] {
                    self.spice_sources[i / 2] =
                        Some(SpiceSourceLink { volt_source: vs, current: 0.0 });
                }
            }
        }
    }

    pub fn set_spice_current(&mut self, i: usize, cur: f64) {
        if let Some(s) = self.spice_sources.get_mut(i).and_then(|s| s.as_mut()) {
            s.current = cur;
        }
    }

    fn set_current_expr_value(&mut self, n: usize, cur: f64) {
        if n == 0 && self.input_pair_count < 9 {
            self.vccs.expr_state.values[8] = cur;
        }
        self.vccs.expr_state.values[n] = cur;
    }
}

impl CircuitElm for CCCSElm {
    fn base(&self) -> &ElmBase {
        &self.vccs.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.vccs.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Cccs
    }
    fn dump_type(&self) -> u32 {
        215
    }
    fn dump_extra(&self) -> String {
        self.vccs.dump_extra_vccs()
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        self.vccs.input_count + 2
    }
    fn voltage_source_count(&self) -> usize {
        if self.is_spice_style() {
            0
        } else {
            self.input_pair_count
        }
    }
    fn set_voltage_source(&mut self, _j: usize, vs: usize) {
        if self.is_spice_style() {
            self.vccs.chip.pins[self.vccs.input_count].volt_source = vs;
        } else {
            self.vccs.chip.set_voltage_source(_j, vs);
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        n1 / 2 == n2 / 2
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        false
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.vccs.chip.pins[n].current
    }
    fn set_broken(&mut self, b: bool) {
        self.vccs.broken = b;
    }

    // Java CCCSElm.setCurrent (input pairs only, no output branch)
    fn set_current(&mut self, vn: usize, c: f64) {
        let ic = self.vccs.input_count;
        let mut i = 0usize;
        while i != ic {
            if self.vccs.chip.pins[i + 1].volt_source == vn {
                self.vccs.chip.pins[i].current = -c;
                self.vccs.chip.pins[i + 1].current = c;
                return;
            }
            i += 2;
        }
    }

    fn reset(&mut self) {
        self.vccs.chip.reset(&mut self.vccs.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let ic = self.vccs.input_count;
        if self.is_spice_style() {
            for i in (0..ic).step_by(2) {
                if let Some(s) = self.spice_sources.get(i / 2).and_then(|s| *s) {
                    self.vccs.chip.pins[i + 1].volt_source = s.volt_source;
                }
            }
        } else {
            // voltage sources (0V) between C+ and C- so we can measure current
            for i in (0..ic).step_by(2) {
                let vn1 = self.vccs.chip.pins[i + 1].volt_source;
                cx.stamp_voltage_source(self.vccs.b.nodes[i], self.vccs.b.nodes[i + 1], vn1, 0.0);
            }
        }
        cx.stamp_non_linear(self.vccs.b.nodes[ic]);
        cx.stamp_non_linear(self.vccs.b.nodes[ic + 1]);
    }

    // Java CCCSElm.doStep
    fn do_step(&mut self, cx: &mut Cx) {
        let ic = self.vccs.input_count;
        // no current path?  give up
        if self.vccs.broken {
            self.vccs.chip.pins[ic].current = 0.0;
            self.vccs.chip.pins[ic + 1].current = 0.0;
            // avoid singular matrix errors
            cx.stamp_resistor(self.vccs.b.nodes[ic], self.vccs.b.nodes[ic + 1], 1e8);
            return;
        }
        // converged yet?
        let converge_limit = self.vccs.converge_limit(cx) * 0.1;
        if self.is_spice_style() {
            // get current from connected voltage sources
            for i in 0..self.input_pair_count {
                let cur = self
                    .spice_sources
                    .get(i)
                    .and_then(|s| *s)
                    .map(|s| s.current)
                    .unwrap_or(0.0);
                self.vccs.chip.pins[i * 2 + 1].current = cur;
            }
        }
        for i in 0..self.input_pair_count {
            let cur = self.vccs.chip.pins[i * 2 + 1].current;
            if (cur - self.last_currents[i]).abs() > converge_limit {
                cx.converged = false;
            }
        }
        let expr_owned = self.vccs.expr.clone();
        if let Some(expr) = expr_owned.as_ref() {
            // calculate output
            for i in 0..self.input_pair_count {
                let cur = self.vccs.chip.pins[i * 2 + 1].current;
                self.set_current_expr_value(i, cur);
            }
            self.vccs.expr_state.t = cx.t;
            let v0 = expr.eval(&self.vccs.expr_state);
            let mut rs = v0;
            self.vccs.chip.pins[ic].current = v0;
            self.vccs.chip.pins[ic + 1].current = -v0;
            for i in 0..self.input_pair_count {
                let cur = self.vccs.chip.pins[i * 2 + 1].current;
                let mut dv = cur - self.last_currents[i];
                if dv.abs() < 1e-6 {
                    dv = 1e-6;
                }
                self.set_current_expr_value(i, cur);
                let v = expr.eval(&self.vccs.expr_state);
                self.set_current_expr_value(i, cur - dv);
                let v2 = expr.eval(&self.vccs.expr_state);
                let mut dx = (v - v2) / dv;
                if dx.abs() < 1e-6 {
                    dx = sign(dx, 1e-6);
                }
                cx.stamp_cccs(
                    self.vccs.b.nodes[ic + 1],
                    self.vccs.b.nodes[ic],
                    self.vccs.chip.pins[i * 2 + 1].volt_source,
                    dx,
                );
                // adjust right side
                rs -= dx * cur;
                self.set_current_expr_value(i, cur);
            }
            cx.stamp_current_source(self.vccs.b.nodes[ic + 1], self.vccs.b.nodes[ic], rs);
        }
        for i in 0..self.input_pair_count {
            self.last_currents[i] = self.vccs.chip.pins[i * 2 + 1].current;
        }
    }

    fn set_points(&mut self) {
        self.vccs.chip_points();
    }
    fn get_post(&self, n: usize) -> Pt {
        self.vccs.chip.get_post(n)
    }
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.vccs.b, xx, yy, grid);
        self.set_points();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.vccs.draw_vccs(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.vccs.chip.get_info("CCCS", &self.vccs.b.volts, arr);
        arr.push(format!(
            "I = {}",
            get_current_text(self.vccs.chip.pins[self.vccs.input_count].current)
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.vccs.get_vccs_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 1 {
            if let EditValue::Num(x) = v {
                // make sure number of inputs is even
                if *x < 0.0 || *x > 8.0 || (*x as i64) % 2 == 1 {
                    return false;
                }
                self.vccs.input_count = *x as usize;
                self.setup_pins();
                self.set_points();
            }
        } else {
            self.vccs.set_vccs_edit_value(n, v);
        }
        false
    }
}
