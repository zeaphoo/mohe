//! AntennaElm (fixed multi-tone RF signal rail), port of AntennaElm.java.

use super::rail::RailElm;
use super::voltage::WF_AC;
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;

pub struct AntennaElm {
    pub r: RailElm,
    pub fmphase: f64,
}

impl AntennaElm {
    pub fn new(x: i32, y: i32) -> Self {
        AntennaElm {
            r: RailElm::new_wf(x, y, WF_AC),
            fmphase: 0.0,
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
        let mut r = RailElm::from_dump_base(x, y, x2, y2, f, toks);
        r.waveform = WF_AC;
        AntennaElm { r, fmphase: 0.0 }
    }

    pub fn get_voltage(&self, cx: &Cx) -> f64 {
        let pi = std::f64::consts::PI;
        let t = cx.t;
        let fm = 3.0 * self.fmphase.sin();
        (2.0 * pi * t * 3000.0).sin() * (1.3 + (2.0 * pi * t * 12.0).sin()) * 3.0
            + (2.0 * pi * t * 2710.0).sin() * (1.3 + (2.0 * pi * t * 13.0).sin()) * 3.0
            + (2.0 * pi * t * 2433.0).sin() * (1.3 + (2.0 * pi * t * 14.0).sin()) * 3.0
            + fm
    }
}

impl CircuitElm for AntennaElm {
    fn base(&self) -> &ElmBase {
        &self.r.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.r.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Antenna
    }
    fn dump_type(&self) -> u32 {
        b'A' as u32
    }
    fn dump_extra(&self) -> String {
        self.r.dump_extra_rail()
    }

    fn post_count(&self) -> usize {
        1
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        true
    }
    fn get_voltage_diff(&self) -> f64 {
        self.r.b.volts[0]
    }
    fn get_power(&self) -> f64 {
        -self.get_voltage_diff() * self.r.b.current
    }
    fn is_voltage_like(&self) -> bool {
        true
    }
    fn values_at_end(&self) -> bool {
        true
    }

    fn stamp(&mut self, cx: &mut Cx) {
        // waveform is WF_AC: variable voltage source
        self.r.stamp_rail(cx);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        let v = self.get_voltage(cx);
        let (n0, vs) = (self.r.b.nodes[0], self.r.b.volt_source);
        cx.update_voltage_source(0, n0, vs, v);
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        let pi = std::f64::consts::PI;
        self.fmphase +=
            2.0 * pi * (2200.0 + (2.0 * pi * cx.t * 13.0).sin() * 100.0) * cx.time_step;
    }
    fn reset(&mut self) {
        // Java does not reset fmphase (no reset override in AntennaElm)
        self.r.reset_rail();
    }

    fn set_points(&mut self) {
        self.r.set_points_rail();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.r.draw_rail(g, Some("Ant"), 0.0);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.r.get_rail_info(arr);
    }

    // Java AntennaElm.getEditInfo returns null
    fn get_edit_info(&self, _n: usize) -> Option<EditInfo> {
        None
    }
    fn set_edit_value(&mut self, _n: usize, _v: &EditValue) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::{dump_elm, Toks};

    #[test]
    fn dump_round_trip() {
        let mut toks = Toks::new("1 40.0 5.0 0.0 0.0 0.5");
        let e = AntennaElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(dump_elm(&e), "A 112 64 112 144 0 1 40.0 5.0 0.0 0.0 0.5");
    }

    #[test]
    fn waveform_forced_to_ac() {
        let mut toks = Toks::new("4 40.0 5.0 0.0 0.0 0.5");
        let e = AntennaElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(e.r.waveform, WF_AC);
        assert_eq!(dump_elm(&e), "A 112 64 112 144 0 1 40.0 5.0 0.0 0.0 0.5");
    }

    #[test]
    fn new_defaults() {
        let e = AntennaElm::new(112, 64);
        assert_eq!(dump_elm(&e), "A 112 64 112 64 0 1 40.0 5.0 0.0 0.0 0.5");
    }
}
