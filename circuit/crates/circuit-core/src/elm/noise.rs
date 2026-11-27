//! NoiseElm (random noise voltage rail), port of NoiseElm.java.
//! Note: current Java dumps noise rails as 'R' with waveform WF_NOISE;
//! the 'n' type is kept for reading old files (and used here per spec).

use super::rail::RailElm;
use super::voltage::WF_NOISE;
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;

pub struct NoiseElm {
    pub r: RailElm,
}

impl NoiseElm {
    pub fn new(x: i32, y: i32) -> Self {
        NoiseElm {
            r: RailElm::new_wf(x, y, WF_NOISE),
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
        r.waveform = WF_NOISE;
        NoiseElm { r }
    }
}

impl CircuitElm for NoiseElm {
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
        ElmKind::Noise
    }
    fn dump_type(&self) -> u32 {
        b'n' as u32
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
        self.r.stamp_rail(cx);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.r.do_step_rail(cx);
    }
    fn step_finished(&mut self, _cx: &mut Cx) {
        self.r.step_noise();
    }
    fn reset(&mut self) {
        self.r.reset_rail();
    }

    fn set_points(&mut self) {
        self.r.set_points_rail();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let v = self.r.text_voltage();
        self.r.draw_rail(g, None, v);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.r.get_rail_info(arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.r.get_rail_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.r.set_rail_edit_value(n, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::{dump_elm, Toks};

    #[test]
    fn dump_round_trip() {
        let mut toks = Toks::new("6 40.0 5.0 0.0 0.0 0.5");
        let e = NoiseElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(dump_elm(&e), "n 112 64 112 144 0 6 40.0 5.0 0.0 0.0 0.5");
    }

    #[test]
    fn waveform_forced_to_noise() {
        // whatever waveform token is dumped, NoiseElm forces WF_NOISE
        let mut toks = Toks::new("0 40.0 5.0 0.0 0.0 0.5");
        let e = NoiseElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(e.r.waveform, WF_NOISE);
        assert_eq!(dump_elm(&e), "n 112 64 112 144 0 6 40.0 5.0 0.0 0.0 0.5");
    }

    #[test]
    fn new_defaults() {
        let e = NoiseElm::new(112, 64);
        assert_eq!(dump_elm(&e), "n 112 64 112 64 0 6 40.0 5.0 0.0 0.0 0.5");
    }
}
