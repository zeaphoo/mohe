//! InductorElm + Inductor companion model, port of InductorElm.java / Inductor.java.

use super::{draw_coil, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm, FLAG_BACK_EULER};
use crate::cx::Cx;
use crate::draw::DrawCtx;

// companion model (Norton equivalent) shared with transformer ports later
pub struct Inductor {
    pub inductance: f64,
    pub comp_resistance: f64,
    pub current: f64,
    pub cur_source_value: f64,
    pub flags: u32,
    pub nodes: [usize; 2],
}

impl Inductor {
    pub fn new() -> Self {
        Inductor {
            inductance: 0.0,
            comp_resistance: 0.0,
            current: 0.0,
            cur_source_value: 0.0,
            flags: 0,
            nodes: [0, 0],
        }
    }
    pub fn setup(&mut self, inductance: f64, current: f64, flags: u32) {
        self.inductance = inductance;
        self.current = current;
        self.flags = flags;
    }
    pub fn is_trapezoidal(&self) -> bool {
        self.flags & FLAG_BACK_EULER == 0
    }
    pub fn reset(&mut self) {
        // set curSourceValue here in case an inductor node is node 0 and
        // calculateCurrent() gets called before startIteration()
        self.current = 0.0;
        self.cur_source_value = 0.0;
    }
    pub fn stamp(&mut self, cx: &mut Cx, n0: usize, n1: usize) {
        self.nodes = [n0, n1];
        if self.is_trapezoidal() {
            self.comp_resistance = 2.0 * self.inductance / cx.time_step;
        } else {
            self.comp_resistance = self.inductance / cx.time_step;
        }
        cx.stamp_resistor(n0, n1, self.comp_resistance);
        cx.stamp_right_side_changes(n0);
        cx.stamp_right_side_changes(n1);
    }
    pub fn start_iteration(&mut self, volt_diff: f64) {
        if self.is_trapezoidal() {
            self.cur_source_value = volt_diff / self.comp_resistance + self.current;
        } else {
            self.cur_source_value = self.current;
        }
    }
    pub fn calculate_current(&mut self, volt_diff: f64) -> f64 {
        // compResistance might be 0 if called before stamp()
        if self.comp_resistance > 0.0 {
            self.current = volt_diff / self.comp_resistance + self.cur_source_value;
        }
        self.current
    }
    pub fn do_step(&mut self, cx: &mut Cx, _volt_diff: f64) {
        cx.stamp_current_source(self.nodes[0], self.nodes[1], self.cur_source_value);
    }
}

pub struct InductorElm {
    pub b: ElmBase,
    pub ind: Inductor,
    pub inductance: f64,
}

impl InductorElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut ind = Inductor::new();
        ind.setup(1.0, 0.0, 0);
        InductorElm {
            b: ElmBase::new(x, y, 0, 2),
            ind,
            inductance: 1.0,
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
        let mut e = InductorElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.inductance = toks.next_f64().unwrap_or(1.0);
        e.b.current = toks.next_f64().unwrap_or(0.0);
        e.ind.setup(e.inductance, e.b.current, f);
        e.set_points();
        e
    }
}

impl CircuitElm for InductorElm {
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
        ElmKind::Inductor
    }
    fn dump_type(&self) -> u32 {
        b'l' as u32
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!("{} {}", fmt_f64(self.inductance), fmt_f64(self.b.current))
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(32.0);
    }

    fn reset(&mut self) {
        self.b.current = 0.0;
        self.b.volts[0] = 0.0;
        self.b.volts[1] = 0.0;
        self.b.cur_count = 0.0;
        self.ind.reset();
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        self.ind.stamp(cx, n0, n1);
    }
    fn start_iteration(&mut self, _cx: &mut Cx) {
        let vd = self.b.volts[0] - self.b.volts[1];
        self.ind.start_iteration(vd);
    }
    fn calculate_current(&mut self) {
        let vd = self.b.volts[0] - self.b.volts[1];
        self.b.current = self.ind.calculate_current(vd);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        let vd = self.b.volts[0] - self.b.volts[1];
        self.ind.do_step(cx, vd);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 8.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        self.draw_2_leads(g);
        self.set_power_color(g);
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        draw_coil(g, hs, l1, l2);
        if g.show_values {
            let s = super::get_short_unit_text(self.inductance, "H");
            self.draw_values(g, &s, hs);
        }
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("inductor".to_string());
        self.get_basic_info(arr);
        arr.push(format!(
            "L = {}",
            super::get_unit_text(self.inductance, "H")
        ));
        arr.push(format!("P = {}", super::get_unit_text(self.get_power(), "W")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Inductance (H)", self.inductance)),
            1 => Some(EditInfo::checkbox(
                "Trapezoidal Approximation",
                self.ind.is_trapezoidal(),
            )),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.inductance = *x;
                }
            }
            (1, EditValue::Bool(b)) => {
                if *b {
                    self.b.flags &= !FLAG_BACK_EULER;
                } else {
                    self.b.flags |= FLAG_BACK_EULER;
                }
            }
            _ => {}
        }
        self.ind
            .setup(self.inductance, self.b.current, self.b.flags);
        false
    }
}
