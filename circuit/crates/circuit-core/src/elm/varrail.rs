//! VarRailElm (adjustable voltage rail with slider), port of VarRailElm.java.

use super::rail::RailElm;
use super::voltage::WF_VAR;
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;

pub struct VarRailElm {
    pub r: RailElm,
    pub slider_text: String,
    // slider position 0..100 (Java Scrollbar value)
    pub slider_value: f64,
}

fn slider_pos(frequency: f64, bias: f64, max_voltage: f64) -> f64 {
    let d = max_voltage - bias;
    if d == 0.0 {
        return 0.0;
    }
    let v = (frequency - bias) * 100.0 / d;
    if !v.is_finite() {
        0.0
    } else {
        v.clamp(0.0, 100.0)
    }
}

impl VarRailElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut r = RailElm::new_wf(x, y, WF_VAR);
        // Java constructor: frequency = maxVoltage
        r.frequency = r.max_voltage;
        let slider_value = slider_pos(r.frequency, r.bias, r.max_voltage);
        VarRailElm {
            r,
            slider_text: "Voltage".to_string(),
            slider_value,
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
        let r = RailElm::from_dump_base(x, y, x2, y2, f, toks);
        let mut text = toks.rest_joined();
        if text.is_empty() {
            text = "Voltage".to_string();
        }
        // Java: sliderText.replaceAll("%2[bB]", "+")
        let text = text.replace("%2B", "+").replace("%2b", "+");
        // Java createSlider: slider position from dumped frequency
        let slider_value = slider_pos(r.frequency, r.bias, r.max_voltage);
        VarRailElm {
            r,
            slider_text: text,
            slider_value,
        }
    }

    // Java getVoltage(): maps slider position into [bias, maxVoltage]
    pub fn get_voltage(&mut self) -> f64 {
        let sv = self.slider_value;
        self.r.var_rail_voltage(sv)
    }

    // app/UI hook: set slider position (0..100)
    pub fn set_slider(&mut self, v: f64) {
        self.slider_value = v.clamp(0.0, 100.0);
    }
}

impl CircuitElm for VarRailElm {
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
        ElmKind::VarRail
    }
    fn dump_type(&self) -> u32 {
        172
    }
    fn dump_extra(&self) -> String {
        // Java: super.dump() + " " + sliderText with "+" escaped as %2B
        format!(
            "{} {}",
            self.r.dump_extra_rail(),
            self.slider_text.replace('+', "%2B")
        )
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
        // waveform is WF_VAR: VoltageElm.getVoltage would return 0; the
        // override reads the slider (Java VarRailElm.getVoltage)
        let v = self.get_voltage();
        let (n0, vs) = (self.r.b.nodes[0], self.r.b.volt_source);
        cx.update_voltage_source(0, n0, vs, v);
    }
    fn reset(&mut self) {
        self.r.reset_rail();
    }

    fn set_points(&mut self) {
        self.r.set_points_rail();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let v = self.get_voltage();
        self.r.draw_rail(g, None, v);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.r.get_rail_info(arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Min Voltage", self.r.bias)),
            1 => Some(EditInfo::value("Max Voltage", self.r.max_voltage)),
            2 => Some(EditInfo::text("Slider Text", self.slider_text.clone())),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.r.bias = *x;
                }
            }
            1 => {
                if let EditValue::Num(x) = v {
                    self.r.max_voltage = *x;
                }
            }
            2 => {
                if let EditValue::Text(s) = v {
                    self.slider_text = s.clone();
                }
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dump::{dump_elm, Toks};

    #[test]
    fn dump_round_trip_with_escaped_text() {
        let mut toks = Toks::new("7 3.0 5.0 0.0 0.0 0.5 My%2BRail");
        let e = VarRailElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(e.slider_text, "My+Rail");
        // slider position from dumped frequency: (3-0)*100/5 = 60
        assert!((e.slider_value - 60.0).abs() < 1e-9);
        assert_eq!(dump_elm(&e), "172 112 64 112 144 0 7 3.0 5.0 0.0 0.0 0.5 My%2BRail");
    }

    #[test]
    fn default_text_when_missing() {
        let mut toks = Toks::new("7 5.0 5.0 0.0 0.0 0.5");
        let e = VarRailElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert_eq!(e.slider_text, "Voltage");
        assert_eq!(dump_elm(&e), "172 112 64 112 144 0 7 5.0 5.0 0.0 0.0 0.5 Voltage");
    }

    #[test]
    fn new_defaults() {
        let e = VarRailElm::new(112, 64);
        // Java constructor: waveform VAR, frequency = maxVoltage, text "Voltage"
        assert_eq!(dump_elm(&e), "172 112 64 112 64 0 7 5.0 5.0 0.0 0.0 0.5 Voltage");
    }
}
