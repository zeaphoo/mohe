//! DC motor element, port of DCMotorElm.java.
//! Based on https://ctms.engin.umich.edu/CTMS/index.php?example=MotorPosition&section=SystemModeling

use super::inductor::Inductor;
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm, FLAG_BACK_EULER};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::fmt_f64;
use crate::geom::{interp_point, Pt};
use crate::unitfmt::get_unit_text;
use std::f64::consts::PI;

pub struct DcMotorElm {
    pub b: ElmBase,
    pub ind: Inductor,
    pub ind_inertia: Inductor,
    pub inductance: f64,
    pub resistance: f64,
    pub k: f64,
    pub kb: f64,
    pub j: f64,
    pub b_coef: f64,
    pub gear_ratio: f64,
    pub tau: f64,
    pub angle: f64,
    pub speed: f64,
    coil_current: f64,
    inertia_current: f64,
    volt_sources: [usize; 2],
    motor_center: Pt,
}

impl DcMotorElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut ind = Inductor::new();
        ind.setup(0.5, 0.0, FLAG_BACK_EULER);
        let mut ind_inertia = Inductor::new();
        ind_inertia.setup(0.02, 0.0, FLAG_BACK_EULER);
        DcMotorElm {
            b: ElmBase::new(x, y, 0, 6),
            ind,
            ind_inertia,
            inductance: 0.5,
            resistance: 1.0,
            k: 0.15,
            kb: 0.15,
            j: 0.02,
            b_coef: 0.05,
            gear_ratio: 1.0,
            tau: 0.0,
            angle: PI / 2.0,
            speed: 0.0,
            coil_current: 0.0,
            inertia_current: 0.0,
            volt_sources: [0, 0],
            motor_center: Pt::new(0, 0),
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
        let mut e = DcMotorElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 6);
        e.inductance = toks.next_f64().unwrap_or(0.5);
        e.resistance = toks.next_f64().unwrap_or(1.0);
        e.k = toks.next_f64().unwrap_or(0.15);
        e.kb = toks.next_f64().unwrap_or(0.15);
        e.j = toks.next_f64().unwrap_or(0.02);
        e.b_coef = toks.next_f64().unwrap_or(0.05);
        e.gear_ratio = toks.next_f64().unwrap_or(1.0);
        e.tau = toks.next_f64().unwrap_or(0.0);
        e.ind.setup(e.inductance, 0.0, FLAG_BACK_EULER);
        e.ind_inertia.setup(e.j, 0.0, FLAG_BACK_EULER);
        e.set_points();
        e
    }
}

// Java DCMotorElm.interpPointFix: like interpPoint2 offset but unnormalized
fn interp_point_fix(a: Pt, b: Pt, f: f64, g: f64) -> Pt {
    let gx = (b.y - a.y) as f64;
    let gy = (a.x - b.x) as f64;
    Pt::new(
        (a.x as f64 * (1.0 - f) + b.x as f64 * f + g * gx).round() as i32,
        (a.y as f64 * (1.0 - f) + b.y as f64 * f + g * gy).round() as i32,
    )
}

impl CircuitElm for DcMotorElm {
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
        ElmKind::DcMotor
    }
    fn dump_type(&self) -> u32 {
        415
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {} {} {} {} {}",
            fmt_f64(self.inductance),
            fmt_f64(self.resistance),
            fmt_f64(self.k),
            fmt_f64(self.kb),
            fmt_f64(self.j),
            fmt_f64(self.b_coef),
            fmt_f64(self.gear_ratio),
            fmt_f64(self.tau)
        )
    }

    fn internal_node_count(&self) -> usize {
        4
    }
    fn voltage_source_count(&self) -> usize {
        2
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        self.volt_sources[n] = v;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(36.0);
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.motor_center = interp_point(p1, p2, 0.5);
        self.b.alloc_nodes(6);
    }

    fn reset(&mut self) {
        for i in 0..self.b.volts.len().min(6) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
        self.ind.reset();
        self.ind_inertia.reset();
        self.coil_current = 0.0;
        self.inertia_current = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        // electrical part: inductor from motor node 0 to internal node 2
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        let (n2, n3) = (self.b.nodes[2], self.b.nodes[3]);
        self.ind.stamp(cx, n0, n2);
        // resistor from internal node 2 to internal node 3
        cx.stamp_resistor(n2, n3, self.resistance);
        // back emf voltage source from internal node 3 to external node 1
        cx.stamp_voltage_source_var(n3, n1, self.volt_sources[0]);
        // mechanical part: inertia inductor from internal node 4 to 5
        let (n4, n5) = (self.b.nodes[4], self.b.nodes[5]);
        self.ind_inertia.stamp(cx, n4, n5);
        // friction resistor from internal node 5 to ground
        cx.stamp_resistor(n5, 0, self.b_coef);
        // torque voltage source from internal node 4 to ground
        cx.stamp_voltage_source_var(n4, 0, self.volt_sources[1]);
    }

    fn start_iteration(&mut self, cx: &mut Cx) {
        self.ind.start_iteration(self.b.volts[0] - self.b.volts[2]);
        self.ind_inertia
            .start_iteration(self.b.volts[4] - self.b.volts[5]);
        self.angle += self.speed * cx.time_step;
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let (n0, n1) = (self.b.nodes[0], self.b.nodes[1]);
        let (n2, n3) = (self.b.nodes[2], self.b.nodes[3]);
        let (n4, n5) = (self.b.nodes[4], self.b.nodes[5]);
        cx.update_voltage_source(n4, 0, self.volt_sources[1], self.coil_current * self.k);
        cx.update_voltage_source(n3, n1, self.volt_sources[0], self.inertia_current * self.kb);
        self.ind.do_step(cx, self.b.volts[0] - self.b.volts[2]);
        self.ind_inertia.do_step(cx, self.b.volts[4] - self.b.volts[5]);
        let _ = (n0, n2, n5);
    }

    fn calculate_current(&mut self) {
        self.coil_current = self
            .ind
            .calculate_current(self.b.volts[0] - self.b.volts[2]);
        self.inertia_current = self
            .ind_inertia
            .calculate_current(self.b.volts[4] - self.b.volts[5]);
        self.speed = self.inertia_current;
    }

    fn set_current(&mut self, vn: usize, c: f64) {
        if vn == self.volt_sources[0] {
            self.b.current = c;
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let cr = 18;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, cr as f64);
        self.draw_2_leads(g);
        self.do_dots(g);
        self.set_power_color_w(g, 1.0);
        let mc = self.motor_center;
        g.g.set_color(Color::new(165, 165, 165));
        g.g.fill_oval(mc.x - cr, mc.y - cr, cr * 2, cr * 2);
        g.g.set_color(Color::new(10, 10, 10));
        let angle_aux = (self.angle * 300.0).round() / 300.0;
        let inner = (cr as f64 / 2.2) as i32;
        g.g.fill_oval(mc.x - inner, mc.y - inner, 2 * inner, 2 * inner);

        let (lead1, lead2) = (self.b.lead1, self.b.lead2);
        for k in 0..3 {
            let th = angle_aux * self.gear_ratio + k as f64 * PI / 3.0;
            let ps1 = interp_point_fix(lead1, lead2, 0.5 + 0.28 * th.cos(), 0.28 * th.sin());
            let ps2 = interp_point_fix(lead1, lead2, 0.5 - 0.28 * th.cos(), -0.28 * th.sin());
            g.g.set_color(Color::new(10, 10, 10));
            g.g.set_line_width(6.0);
            g.g.line(ps1.x, ps1.y, ps2.x, ps2.y);
            g.g.set_line_width(1.0);
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("DC Motor".to_string());
        self.get_basic_info(arr);
        arr.push(format!(
            "speed = {}",
            get_unit_text(60.0 * self.speed.abs() / (2.0 * PI), "RPM")
        ));
        arr.push(format!("L = {}", get_unit_text(self.inductance, "H")));
        arr.push(format!("R = {}", get_unit_text(self.resistance, "Ω")));
        arr.push(format!("P = {}", get_unit_text(self.get_power(), "W")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Armature inductance (H)", self.inductance)),
            1 => Some(EditInfo::value("Armature Resistance (ohms)", self.resistance)),
            2 => Some(EditInfo::value("Torque constant (Nm/A)", self.k)),
            3 => Some(EditInfo::value("Back emf constant (Vs/rad)", self.kb)),
            4 => Some(EditInfo::value("Moment of inertia (Kg.m^2", self.j)),
            5 => Some(EditInfo::value(
                "Friction coefficient (Nms/rad)",
                self.b_coef,
            )),
            6 => Some(EditInfo::value("Gear Ratio", self.gear_ratio)),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if let EditValue::Num(x) = v {
            if *x > 0.0 {
                match n {
                    0 => {
                        self.inductance = *x;
                        self.ind
                            .setup(self.inductance, self.b.current, FLAG_BACK_EULER);
                    }
                    1 => self.resistance = *x,
                    2 => self.k = *x,
                    3 => self.kb = *x,
                    4 => {
                        self.j = *x;
                        self.ind_inertia
                            .setup(self.j, self.inertia_current, FLAG_BACK_EULER);
                    }
                    5 => self.b_coef = *x,
                    6 => self.gear_ratio = *x,
                    _ => {}
                }
            }
        }
        false
    }
}
