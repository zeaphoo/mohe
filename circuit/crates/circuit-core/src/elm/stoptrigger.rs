//! StopTriggerElm (halts the simulation when a voltage threshold is met),
//! port of StopTriggerElm.java.

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::{get_unit_text, get_voltage_text};

pub struct StopTriggerElm {
    pub b: ElmBase,
    pub trigger_voltage: f64,
    pub triggered: bool,
    pub stopped: bool,
    pub delay: f64,
    pub trigger_time: f64,
    pub trigger_type: i32,
    // sim time at last step_finished (for info text; Java uses sim.t)
    last_t: f64,
}

impl StopTriggerElm {
    pub fn new(x: i32, y: i32) -> Self {
        StopTriggerElm {
            b: ElmBase::new(x, y, 0, 1),
            trigger_voltage: 1.0,
            triggered: false,
            stopped: false,
            delay: 0.0,
            trigger_time: 0.0,
            trigger_type: 0,
            last_t: 0.0,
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
        let mut e = StopTriggerElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 1);
        e.trigger_voltage = toks.next_f64().unwrap_or(1.0);
        e.trigger_type = toks.next_i32().unwrap_or(0);
        e.delay = toks.next_f64().unwrap_or(0.0);
        e
    }
}

impl CircuitElm for StopTriggerElm {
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
        ElmKind::StopTrigger
    }
    fn dump_type(&self) -> u32 {
        408
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {}",
            fmt_f64(self.trigger_voltage),
            self.trigger_type,
            fmt_f64(self.delay)
        )
    }

    fn post_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }

    fn reset(&mut self) {
        self.triggered = false;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.lead1 = Pt::new(0, 0);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        self.stopped = false;
        self.last_t = cx.t;
        let v = self.b.volts[0];
        if !self.triggered
            && ((self.trigger_type == 0 && v >= self.trigger_voltage)
                || (self.trigger_type == 1 && v <= self.trigger_voltage))
        {
            self.triggered = true;
            self.trigger_time = cx.t;
        }
        if self.triggered && cx.t >= self.trigger_time + self.delay {
            self.triggered = false;
            self.stopped = true;
            // Java calls sim.setSimRunning(false); the port's equivalent halt
            // signal is Cx::stop.
            // TODO(paragraph): a "pause without error" mode would be closer to Java.
            cx.stop("stop trigger");
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let selected = self.needs_highlight() || self.stopped;
        let sz = 14.0;
        g.g.set_color(if selected { Color::CYAN } else { g.white_color() });
        let s = "trigger";
        let w = g.g.text_width(s, sz);
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        if dn > 0.0 {
            self.b.lead1 = interp_point(p1, p2, 1.0 - ((w / 2.0 + 8.0) as i32) as f64 / dn);
        }
        let l1 = self.b.lead1;
        self.b.set_bbox_w(p1, l1, 0.0);
        let (x2, y2) = (self.b.x2, self.b.y2);
        g.g.text(s, x2 as f64 - w / 2.0, y2 as f64 + sz * 0.35, sz);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        if selected {
            g.g.set_color(Color::CYAN);
        }
        draw_thick_line(g, p1, l1);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("stop trigger".to_string());
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
        arr.push(format!("Vtrigger = {}", get_voltage_text(self.trigger_voltage)));
        arr.push(if self.triggered {
            format!(
                "stopping in {}",
                get_unit_text(self.trigger_time + self.delay - self.last_t, "s")
            )
        } else if self.stopped {
            "stopped".to_string()
        } else {
            "waiting".to_string()
        });
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Voltage", self.trigger_voltage)),
            1 => Some(EditInfo::choice(
                "Trigger Type",
                vec![">=".into(), "<=".into()],
                self.trigger_type.max(0) as usize,
            )),
            2 => Some(EditInfo::value("Delay (s)", self.delay)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    self.trigger_voltage = *x;
                }
            }
            1 => {
                if let EditValue::Choice(i) = v {
                    self.trigger_type = *i as i32;
                }
            }
            2 => {
                if let EditValue::Num(x) = v {
                    self.delay = *x;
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
    fn dump_round_trip() {
        // delay 1.5E-6 exercises fmt_f64 scientific notation
        let mut toks = Toks::new("2.5 1 1.5E-6");
        let e = StopTriggerElm::from_dump(112, 64, 112, 144, 0, &mut toks);
        assert!((e.trigger_voltage - 2.5).abs() < 1e-12);
        assert_eq!(e.trigger_type, 1);
        assert!((e.delay - 1.5e-6).abs() < 1e-15);
        assert_eq!(dump_elm(&e), "408 112 64 112 144 0 2.5 1 1.5E-6");
    }

    #[test]
    fn new_defaults() {
        let e = StopTriggerElm::new(112, 64);
        // Java constructor defaults: 1 V, >= trigger, no delay
        assert_eq!(dump_elm(&e), "408 112 64 112 64 0 1.0 0 0.0");
    }
}
