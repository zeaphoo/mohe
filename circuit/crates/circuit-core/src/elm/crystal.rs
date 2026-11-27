//! CrystalElm, port of CrystalElm.java.
//! Java implements this as a CompositeElm of:
//!   CapacitorElm 1 2 (parallel capacitance)
//!   CapacitorElm 1 3 (series capacitance)
//!   InductorElm 3 4
//!   ResistorElm 4 2
//! with external nodes {1, 2}. Here the network is implemented directly with
//! 2 posts and 2 internal nodes (volts[2] = model node 3, volts[3] = model node 4).

use super::inductor::Inductor;
use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, Pt};

const INITIAL_VOLTAGE: f64 = 1e-3;

// trapezoidal capacitor companion model (internal caps have no flags)
struct CapModel {
    capacitance: f64,
    comp_resistance: f64,
    volt_diff: f64,
    cur_source_value: f64,
    current: f64,
}

impl CapModel {
    fn new(capacitance: f64) -> Self {
        CapModel {
            capacitance,
            comp_resistance: 0.0,
            volt_diff: INITIAL_VOLTAGE,
            cur_source_value: 0.0,
            current: 0.0,
        }
    }
    fn stamp(&mut self, cx: &mut Cx, n0: usize, n1: usize) {
        self.comp_resistance = cx.time_step / (2.0 * self.capacitance);
        cx.stamp_resistor(n0, n1, self.comp_resistance);
        cx.stamp_right_side_changes(n0);
        cx.stamp_right_side_changes(n1);
    }
    fn start_iteration(&mut self) {
        self.cur_source_value = -self.volt_diff / self.comp_resistance - self.current;
    }
    fn calculate_current(&mut self, volt_diff: f64) {
        if self.comp_resistance > 0.0 {
            self.current = volt_diff / self.comp_resistance + self.cur_source_value;
        }
    }
    fn do_step(&mut self, cx: &mut Cx, n0: usize, n1: usize) {
        cx.stamp_current_source(n0, n1, self.cur_source_value);
    }
    fn reset(&mut self) {
        self.volt_diff = INITIAL_VOLTAGE;
        self.cur_source_value = 0.0;
        self.current = 0.0;
    }
}

pub struct CrystalElm {
    pub b: ElmBase,
    pub parallel_capacitance: f64,
    pub series_capacitance: f64,
    pub inductance: f64,
    pub resistance: f64,
    cap_parallel: CapModel, // nodes 0-1
    cap_series: CapModel,   // nodes 0-2
    ind: Inductor,          // nodes 2-3
    plate1: (Pt, Pt),
    plate2: (Pt, Pt),
    sandwich: [Pt; 4],
}

impl CrystalElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut ind = Inductor::new();
        ind.setup(2.5e-3, 0.0, 0);
        CrystalElm {
            b: ElmBase::new(x, y, 0, 4), // 2 posts + 2 internal nodes
            parallel_capacitance: 28.7e-12,
            series_capacitance: 0.1e-12,
            inductance: 2.5e-3,
            resistance: 6.4,
            cap_parallel: CapModel::new(28.7e-12),
            cap_series: CapModel::new(0.1e-12),
            ind,
            plate1: (Pt::new(0, 0), Pt::new(0, 0)),
            plate2: (Pt::new(0, 0), Pt::new(0, 0)),
            sandwich: [Pt::new(0, 0); 4],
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
        let mut e = CrystalElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 4);
        // four escaped sub-element dumps (composite format):
        // "flags capacitance voltDiff initialVoltage" for each capacitor,
        // "flags inductance current" for the inductor, "flags resistance" for the resistor
        if let Some(t) = toks.next_str() {
            let un = crate::dump::unescape(t);
            let mut st = crate::dump::Toks::new(&un);
            st.next_f64(); // sub-element flags
            e.parallel_capacitance = st.next_f64().unwrap_or(28.7e-12);
            let vd = st.next_f64().unwrap_or(0.0);
            e.cap_parallel.volt_diff = vd;
        }
        if let Some(t) = toks.next_str() {
            let un = crate::dump::unescape(t);
            let mut st = crate::dump::Toks::new(&un);
            st.next_f64();
            e.series_capacitance = st.next_f64().unwrap_or(0.1e-12);
            let vd = st.next_f64().unwrap_or(0.0);
            e.cap_series.volt_diff = vd;
        }
        if let Some(t) = toks.next_str() {
            let un = crate::dump::unescape(t);
            let mut st = crate::dump::Toks::new(&un);
            st.next_f64();
            e.inductance = st.next_f64().unwrap_or(2.5e-3);
            let c = st.next_f64().unwrap_or(0.0);
            e.b.current = c;
        }
        if let Some(t) = toks.next_str() {
            let un = crate::dump::unescape(t);
            let mut st = crate::dump::Toks::new(&un);
            st.next_f64();
            e.resistance = st.next_f64().unwrap_or(6.4);
        }
        e.init_crystal();
        e.set_points();
        e
    }

    fn init_crystal(&mut self) {
        self.cap_parallel.capacitance = self.parallel_capacitance;
        self.cap_series.capacitance = self.series_capacitance;
        let cur = self.ind.current;
        self.ind.setup(self.inductance, cur, 0);
    }

    fn resistor_current(&self) -> f64 {
        (self.b.volts[3] - self.b.volts[1]) / self.resistance
    }
}

impl CircuitElm for CrystalElm {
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
        ElmKind::Crystal
    }
    fn dump_type(&self) -> u32 {
        412
    }
    fn dump_extra(&self) -> String {
        use crate::dump::{escape, fmt_f64};
        let cap1 = format!(
            "0 {} {} {}",
            fmt_f64(self.parallel_capacitance),
            fmt_f64(self.cap_parallel.volt_diff),
            fmt_f64(INITIAL_VOLTAGE)
        );
        let cap2 = format!(
            "0 {} {} {}",
            fmt_f64(self.series_capacitance),
            fmt_f64(self.cap_series.volt_diff),
            fmt_f64(INITIAL_VOLTAGE)
        );
        let ind = format!("0 {} {}", fmt_f64(self.inductance), fmt_f64(self.ind.current));
        let res = format!("0 {}", fmt_f64(self.resistance));
        format!(
            "{} {} {} {}",
            escape(&cap1),
            escape(&cap2),
            escape(&ind),
            escape(&res)
        )
    }

    fn post_count(&self) -> usize {
        2
    }
    fn internal_node_count(&self) -> usize {
        2
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let dn = self.b.dn;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let f = (dn / 2.0 - 10.0) / dn;
        self.b.lead1 = interp_point(p1, p2, f);
        self.b.lead2 = interp_point(p1, p2, 1.0 - f);
        self.plate1 = interp_point2(p1, p2, f, 8.0);
        self.plate2 = interp_point2(p1, p2, 1.0 - f, 8.0);
        let f2 = (dn / 2.0 - 5.0) / dn;
        let (s0, s1) = interp_point2(p1, p2, f2, 10.0);
        let (s3, s2) = interp_point2(p1, p2, 1.0 - f2, 10.0);
        self.sandwich = [s0, s1, s2, s3];
    }

    fn reset(&mut self) {
        for v in self.b.volts.iter_mut() {
            *v = 0.0;
        }
        self.b.cur_count = 0.0;
        self.b.current = 0.0;
        self.cap_parallel.reset();
        self.cap_series.reset();
        self.ind.reset();
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (n0, n1, n2, n3) = (
            self.b.nodes[0],
            self.b.nodes[1],
            self.b.nodes[2],
            self.b.nodes[3],
        );
        self.cap_parallel.stamp(cx, n0, n1);
        self.cap_series.stamp(cx, n0, n2);
        self.ind.stamp(cx, n2, n3);
        cx.stamp_resistor(n3, n1, self.resistance);
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        self.cap_parallel.start_iteration();
        self.cap_series.start_iteration();
        let vd = self.b.volts[2] - self.b.volts[3];
        self.ind.start_iteration(vd);
    }

    fn calculate_current(&mut self) {
        self.cap_parallel.calculate_current(self.b.volts[0] - self.b.volts[1]);
        self.cap_series.calculate_current(self.b.volts[0] - self.b.volts[2]);
        self.ind.calculate_current(self.b.volts[2] - self.b.volts[3]);
        // Java: current = getCurrentIntoNode(1)
        self.b.current = self.cap_parallel.current + self.resistor_current();
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let (n0, n1, n2) = (self.b.nodes[0], self.b.nodes[1], self.b.nodes[2]);
        self.cap_parallel.do_step(cx, n0, n1);
        self.cap_series.do_step(cx, n0, n2);
        let vd = self.b.volts[2] - self.b.volts[3];
        self.ind.do_step(cx, vd);
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        match n {
            0 => -self.cap_parallel.current - self.cap_series.current,
            1 => self.cap_parallel.current + self.resistor_current(),
            2 => self.cap_series.current - self.ind.current,
            _ => self.ind.current - self.resistor_current(),
        }
    }

    fn can_view_in_scope(&self) -> bool {
        true
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 12.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);

        // draw first lead and plate
        self.set_voltage_color(g, self.b.volts[0]);
        draw_thick_line(g, p1, self.b.lead1);
        self.set_power_color(g);
        draw_thick_line(g, self.plate1.0, self.plate1.1);
        if g.show_power {
            g.g.set_color(crate::color::Color::GRAY);
        }

        // draw second lead and plate
        self.set_voltage_color(g, self.b.volts[1]);
        draw_thick_line(g, p2, self.b.lead2);
        self.set_power_color(g);
        draw_thick_line(g, self.plate2.0, self.plate2.1);

        // quartz sandwich
        self.set_voltage_color(g, 0.5 * (self.b.volts[0] + self.b.volts[1]));
        for i in 0..4 {
            draw_thick_line(g, self.sandwich[i], self.sandwich[(i + 1) % 4]);
        }

        self.update_dot_count(g);
        if !g.drag_elm_active {
            let cc = self.b.cur_count;
            let (l1, l2) = (self.b.lead1, self.b.lead2);
            self.draw_dots(g, p1, l1, cc);
            self.draw_dots(g, p2, l2, -cc);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("crystal".to_string());
        self.get_basic_info(arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Parallel Capacitance (F)", self.parallel_capacitance)),
            1 => Some(EditInfo::value("Series Capacitance (F)", self.series_capacitance)),
            2 => Some(EditInfo::value("Inductance (H)", self.inductance)),
            3 => Some(EditInfo::value("Resistance (\u{03a9})", self.resistance)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if *x > 0.0 {
                match n {
                    0 => self.parallel_capacitance = *x,
                    1 => self.series_capacitance = *x,
                    2 => self.inductance = *x,
                    3 => self.resistance = *x,
                    _ => {}
                }
            }
        }
        self.init_crystal();
        false
    }
}
