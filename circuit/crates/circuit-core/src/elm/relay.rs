//! Relay elements, port of RelayElm.java and TimeDelayRelayElm.java.
//!
//! Relay node layout: 0 = switch, 1 = switch end 1, 2 = switch end 2, ...
//! 3n = coil, 3n+1 = coil, 3n+2 = end of coil resistor (internal).

use super::chip::{chip_drag, ChipElm, ChipPin, SIDE_E, SIDE_W};
use super::{
    draw_coil, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm,
};
use super::inductor::Inductor;
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::fmt_f64;
use crate::geom::{interp_point, interp_point_off, Grid, Pt};
use crate::unitfmt::{get_current_d_text, get_voltage_d_text};

const FLAG_SWAP_COIL: u32 = 1;

pub struct RelayElm {
    pub b: ElmBase,
    pub inductance: f64,
    pub ind: Inductor,
    pub r_on: f64,
    pub r_off: f64,
    pub on_current: f64,
    pub coil_r: f64,
    pub pole_count: usize,
    pub coil_current: f64,
    switch_current: Vec<f64>,
    switch_cur_count: Vec<f64>,
    coil_cur_count: f64,
    d_position: f64,
    i_position: usize,
    openhs: i32,
    n_coil1: usize,
    n_coil2: usize,
    n_coil3: usize,
    coil_posts: [Pt; 2],
    coil_leads: [Pt; 2],
    swposts: Vec<[Pt; 3]>,
    swpoles: Vec<[Pt; 3]>,
    pt_switch: Vec<Pt>,
}

impl RelayElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut b = ElmBase::new(x, y, 0, 6);
        b.no_diagonal = true;
        let mut ind = Inductor::new();
        ind.setup(0.2, 0.0, super::FLAG_BACK_EULER);
        RelayElm {
            b,
            inductance: 0.2,
            ind,
            r_on: 0.05,
            r_off: 1e6,
            on_current: 0.02,
            coil_r: 20.0,
            pole_count: 1,
            coil_current: 0.0,
            switch_current: vec![0.0],
            switch_cur_count: vec![0.0],
            coil_cur_count: 0.0,
            d_position: 0.0,
            i_position: 0,
            openhs: 0,
            n_coil1: 3,
            n_coil2: 4,
            n_coil3: 5,
            coil_posts: [Pt::new(0, 0); 2],
            coil_leads: [Pt::new(0, 0); 2],
            swposts: Vec::new(),
            swpoles: Vec::new(),
            pt_switch: Vec::new(),
        }
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, toks: &mut crate::dump::Toks) -> Self {
        let mut e = RelayElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 6);
        e.b.no_diagonal = true;
        e.pole_count = (toks.next_i32().unwrap_or(1)).max(1) as usize;
        e.inductance = toks.next_f64().unwrap_or(0.2);
        e.coil_current = toks.next_f64().unwrap_or(0.0);
        e.r_on = toks.next_f64().unwrap_or(0.05);
        e.r_off = toks.next_f64().unwrap_or(1e6);
        e.on_current = toks.next_f64().unwrap_or(0.02);
        e.coil_r = toks.next_f64().unwrap_or(20.0);
        e.ind
            .setup(e.inductance, e.coil_current, super::FLAG_BACK_EULER);
        e.set_points();
        e
    }

    fn setup_poles(&mut self) {
        self.n_coil1 = 3 * self.pole_count;
        self.n_coil2 = self.n_coil1 + 1;
        self.n_coil3 = self.n_coil1 + 2;
        if self.switch_current.len() != self.pole_count {
            self.switch_current = vec![0.0; self.pole_count];
            self.switch_cur_count = vec![0.0; self.pole_count];
        }
    }
}

impl CircuitElm for RelayElm {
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
        ElmKind::Relay
    }
    fn dump_type(&self) -> u32 {
        178
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {} {} {} {}",
            self.pole_count,
            fmt_f64(self.inductance),
            fmt_f64(self.coil_current),
            fmt_f64(self.r_on),
            fmt_f64(self.r_off),
            fmt_f64(self.on_current),
            fmt_f64(self.coil_r)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        2 + self.pole_count * 3
    }
    fn internal_node_count(&self) -> usize {
        1
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.setup_poles();
        self.b.alloc_nodes(3 * self.pole_count + 3);
        self.openhs = -self.b.dsign * 16;

        // switch
        self.b.calc_leads(32.0);
        self.swposts = vec![[Pt::new(0, 0); 3]; self.pole_count];
        self.swpoles = vec![[Pt::new(0, 0); 3]; self.pole_count];
        let (lead1, lead2) = (self.b.lead1, self.b.lead2);
        let (p1, p2) = (self.b.point1, self.b.point2);
        let oh = self.openhs;
        for i in 0..self.pole_count {
            let i = i as i32;
            let base = -oh * 3 * i;
            self.swpoles[i as usize][0] = interp_point_off(lead1, lead2, 0.0, base as f64);
            self.swpoles[i as usize][1] = interp_point_off(lead1, lead2, 1.0, (base - oh) as f64);
            self.swpoles[i as usize][2] = interp_point_off(lead1, lead2, 1.0, (base + oh) as f64);
            self.swposts[i as usize][0] = interp_point_off(p1, p2, 0.0, base as f64);
            self.swposts[i as usize][1] = interp_point_off(p1, p2, 1.0, (base - oh) as f64);
            self.swposts[i as usize][2] = interp_point_off(p1, p2, 1.0, (base + oh) as f64);
        }

        // coil
        let x = if self.b.flags & FLAG_SWAP_COIL != 0 { 1 } else { 0 };
        self.coil_posts[0] = interp_point_off(p1, p2, x as f64, (oh * 2) as f64);
        self.coil_posts[1] = interp_point_off(p1, p2, x as f64, (oh * 3) as f64);
        self.coil_leads[0] = interp_point_off(p1, p2, 0.5, (oh * 2) as f64);
        self.coil_leads[1] = interp_point_off(p1, p2, 0.5, (oh * 3) as f64);

        self.pt_switch = vec![Pt::new(0, 0); self.pole_count];
    }

    fn get_post(&self, n: usize) -> Pt {
        if n < 3 * self.pole_count {
            self.swposts[n / 3][n % 3]
        } else {
            self.coil_posts[n - 3 * self.pole_count]
        }
    }

    fn reset(&mut self) {
        let n = self.post_count() + self.internal_node_count();
        for i in 0..self.b.volts.len().min(n) {
            self.b.volts[i] = 0.0;
        }
        self.b.cur_count = 0.0;
        self.ind.reset();
        self.coil_current = 0.0;
        self.coil_cur_count = 0.0;
        for i in 0..self.pole_count {
            self.switch_current[i] = 0.0;
            self.switch_cur_count[i] = 0.0;
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        // inductor from coil post 1 to internal node
        let (n1, n3) = (self.b.nodes[self.n_coil1], self.b.nodes[self.n_coil3]);
        self.ind.stamp(cx, n1, n3);
        // resistor from internal node to coil post 2
        let n2 = self.b.nodes[self.n_coil2];
        cx.stamp_resistor(n3, n2, self.coil_r);
        for i in 0..self.pole_count * 3 {
            cx.stamp_non_linear(self.b.nodes[i]);
        }
    }

    fn start_iteration(&mut self, _cx: &mut Cx) {
        let vd = self.b.volts[self.n_coil1] - self.b.volts[self.n_coil3];
        self.ind.start_iteration(vd);

        // magic value to balance operate speed with reset speed semi-realistically
        let magic = 1.3f64;
        let pmult = (magic + 1.0).sqrt();
        let p = self.coil_current * pmult / self.on_current;
        self.d_position = (p * p).abs() - 1.3;
        if self.d_position < 0.0 {
            self.d_position = 0.0;
        }
        if self.d_position > 1.0 {
            self.d_position = 1.0;
        }
        self.i_position = if self.d_position < 0.1 {
            0
        } else if self.d_position > 0.9 {
            1
        } else {
            2
        };
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let vd = self.b.volts[self.n_coil1] - self.b.volts[self.n_coil3];
        self.ind.do_step(cx, vd);
        for p in (0..self.pole_count * 3).step_by(3) {
            let n0 = self.b.nodes[p];
            let n1 = self.b.nodes[p + 1];
            let n2 = self.b.nodes[p + 2];
            cx.stamp_resistor(n0, n1, if self.i_position == 0 { self.r_on } else { self.r_off });
            cx.stamp_resistor(n0, n2, if self.i_position == 1 { self.r_on } else { self.r_off });
        }
    }

    fn calculate_current(&mut self) {
        let vd = self.b.volts[self.n_coil1] - self.b.volts[self.n_coil3];
        self.coil_current = self.ind.calculate_current(vd);

        // actually this isn't correct, since there is a small amount
        // of current through the switch when off
        for p in 0..self.pole_count {
            if self.i_position == 2 {
                self.switch_current[p] = 0.0;
            } else {
                let v = self.b.volts[p * 3] - self.b.volts[p * 3 + 1 + self.i_position];
                self.switch_current[p] = v / self.r_on;
            }
        }
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        if n < 3 * self.pole_count {
            let p = n / 3;
            let k = n % 3;
            if k == 0 {
                -self.switch_current[p]
            } else if k == 1 + self.i_position {
                self.switch_current[p]
            } else {
                0.0
            }
        } else if n == 3 * self.pole_count {
            -self.coil_current
        } else {
            self.coil_current
        }
    }

    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        n1 / 3 == n2 / 3
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (n1, n2) = (self.n_coil1, self.n_coil2);
        for i in 0..2 {
            self.set_voltage_color(g, self.b.volts[n1 + i]);
            draw_thick_line(g, self.coil_leads[i], self.coil_posts[i]);
        }
        let x = if self.b.flags & FLAG_SWAP_COIL != 0 { 1 } else { 0 };
        let w = self.coil_current * (self.b.volts[n1] - self.b.volts[n2]);
        self.set_power_color_w(g, w);
        let dsign = self.b.dsign;
        draw_coil(
            g,
            dsign as f64 * 6.0,
            self.coil_leads[x],
            self.coil_leads[1 - x],
        );

        // draw lines
        g.g.set_color(Color::DARK_GRAY);
        let (p1, p2) = (self.b.point1, self.b.point2);
        let oh = self.openhs;
        let dp = self.d_position;
        let mut lines = vec![Pt::new(0, 0); self.pole_count * 2];
        for i in 0..self.pole_count {
            let i = i as i32;
            if i == 0 {
                lines[0] = interp_point_off(p1, p2, 0.5, (oh * 2 + 5 * dsign - i * oh * 3) as f64);
            } else {
                let off = (oh as f64 * (-i * 3 + 3) as f64 - oh as f64 * 0.5 + oh as f64 * dp) as i32
                    + 5 * dsign;
                lines[(2 * i) as usize] = interp_point_off(p1, p2, 0.5, off as f64);
            }
            let off = (oh as f64 * (-i * 3) as f64 - oh as f64 * 0.5 + oh as f64 * dp) as i32
                - 5 * dsign;
            lines[(2 * i + 1) as usize] = interp_point_off(p1, p2, 0.5, off as f64);
            let (a, b) = (lines[(2 * i) as usize], lines[(2 * i + 1) as usize]);
            g.g.line(a.x, a.y, b.x, b.y);
        }

        for p in 0..self.pole_count {
            for i in 0..3 {
                // draw lead
                self.set_voltage_color(g, self.b.volts[p * 3 + i]);
                draw_thick_line(g, self.swposts[p][i], self.swpoles[p][i]);
            }
            self.pt_switch[p] = interp_point(self.swpoles[p][1], self.swpoles[p][2], dp);
            g.g.set_color(Color::LIGHT_GRAY);
            draw_thick_line(g, self.swpoles[p][0], self.pt_switch[p]);
            let cc = self.update_dot_count_cur(g, self.switch_current[p], self.switch_cur_count[p]);
            self.switch_cur_count[p] = cc;
            self.draw_dots(g, self.swposts[p][0], self.swpoles[p][0], cc);
            if self.i_position != 2 {
                let k = self.i_position + 1;
                self.draw_dots(g, self.swpoles[p][k], self.swposts[p][k], cc);
            }
        }

        let cc = self.update_dot_count_cur(g, self.coil_current, self.coil_cur_count);
        self.coil_cur_count = cc;
        self.draw_dots(g, self.coil_posts[0], self.coil_leads[0], cc);
        self.draw_dots(g, self.coil_leads[0], self.coil_leads[1], cc);
        self.draw_dots(g, self.coil_leads[1], self.coil_posts[1], cc);

        self.draw_posts(g);
        let (a, b) = (self.coil_posts[0], self.coil_leads[1]);
        self.b.set_bbox(a.x, a.y, b.x, b.y);
        let (c, d) = (
            self.swpoles[self.pole_count - 1][0],
            self.swposts[self.pole_count - 1][1],
        );
        self.b.adjust_bbox(c.x, c.y, d.x, d.y);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(
            (if self.i_position == 0 {
                "relay (off)"
            } else if self.i_position == 1 {
                "relay (on)"
            } else {
                "relay"
            })
            .to_string(),
        );
        for i in 0..self.pole_count {
            arr.push(format!(
                "I{} = {}",
                i + 1,
                get_current_d_text(self.switch_current[i])
            ));
        }
        arr.push(format!("coil I = {}", get_current_d_text(self.coil_current)));
        arr.push(format!(
            "coil Vd = {}",
            get_voltage_d_text(self.b.volts[self.n_coil1] - self.b.volts[self.n_coil2])
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Inductance (H)", self.inductance)),
            1 => Some(EditInfo::value("On Resistance (ohms)", self.r_on)),
            2 => Some(EditInfo::value("Off Resistance (ohms)", self.r_off)),
            3 => Some(EditInfo::value("On Current (A)", self.on_current)),
            4 => Some(EditInfo::value("Number of Poles", self.pole_count as f64)),
            5 => Some(EditInfo::value("Coil Resistance (ohms)", self.coil_r)),
            6 => Some(EditInfo::checkbox(
                "Swap Coil Direction",
                self.b.flags & FLAG_SWAP_COIL != 0,
            )),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.inductance = *x;
                    self.ind
                        .setup(self.inductance, self.coil_current, super::FLAG_BACK_EULER);
                }
            }
            (1, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.r_on = *x;
                }
            }
            (2, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.r_off = *x;
                }
            }
            (3, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.on_current = *x;
                }
            }
            (4, EditValue::Num(x)) => {
                if *x >= 1.0 {
                    self.pole_count = *x as usize;
                    self.set_points();
                }
            }
            (5, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.coil_r = *x;
                }
            }
            (6, EditValue::Bool(on)) => {
                if *on {
                    self.b.flags |= FLAG_SWAP_COIL;
                } else {
                    self.b.flags &= !FLAG_SWAP_COIL;
                }
                self.set_points();
            }
            _ => {}
        }
        false
    }
}

pub struct TimeDelayRelayElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    last_transition: f64,
    powered_state: bool,
    on_state: bool,
    resistance: f64,
    pub on_delay: f64,
    pub off_delay: f64,
    pub on_resistance: f64,
    pub off_resistance: f64,
}

const VIN_RESISTANCE: f64 = 10e3;

impl TimeDelayRelayElm {
    fn setup_pins(chip: &mut ChipElm) {
        chip.size_x = 2;
        chip.size_y = 2;
        chip.pins = vec![
            ChipPin::new(1, SIDE_W, "Vin"),
            ChipPin::new(1, SIDE_E, "gnd"),
            ChipPin::new(0, SIDE_W, "in"),
            ChipPin::new(0, SIDE_E, "out"),
        ];
    }

    pub fn new(x: i32, y: i32) -> Self {
        let mut chip = ChipElm::new();
        chip.set_size(2);
        Self::setup_pins(&mut chip);
        let mut b = ElmBase::new(x, y, 0, 4);
        b.no_diagonal = true;
        chip.set_points(&mut b);
        TimeDelayRelayElm {
            b,
            chip,
            last_transition: 0.0,
            powered_state: false,
            on_state: false,
            resistance: 10e6,
            on_delay: 1.0,
            off_delay: 0.0,
            on_resistance: 1.0,
            off_resistance: 10e6,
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
        let mut e = TimeDelayRelayElm::new(x, y);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 4);
        e.b.no_diagonal = true;
        e.on_delay = toks.next_f64().unwrap_or(1.0);
        e.off_delay = toks.next_f64().unwrap_or(0.0);
        e.on_resistance = toks.next_f64().unwrap_or(1.0);
        e.off_resistance = toks.next_f64().unwrap_or(10e6);
        e.resistance = e.off_resistance;
        e.chip.set_points(&mut e.b);
        e
    }
}

impl CircuitElm for TimeDelayRelayElm {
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
        ElmKind::TimeDelayRelay
    }
    fn dump_type(&self) -> u32 {
        414
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {}",
            fmt_f64(self.on_delay),
            fmt_f64(self.off_delay),
            fmt_f64(self.on_resistance),
            fmt_f64(self.off_resistance)
        )
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        4
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.b, xx, yy, grid);
        self.chip.set_points(&mut self.b);
    }

    fn set_points(&mut self) {
        self.chip.set_points(&mut self.b);
    }

    fn get_post(&self, n: usize) -> Pt {
        self.chip.get_post(n)
    }

    fn reset(&mut self) {
        self.last_transition = 0.0;
        self.powered_state = false;
        self.on_state = false;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        self.resistance = if self.on_state {
            self.on_resistance
        } else {
            self.off_resistance
        };
        cx.stamp_resistor(self.b.nodes[0], self.b.nodes[1], VIN_RESISTANCE);
        cx.stamp_non_linear(self.b.nodes[2]);
        cx.stamp_non_linear(self.b.nodes[3]);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        self.resistance = if self.on_state {
            self.on_resistance
        } else {
            self.off_resistance
        };
        cx.stamp_resistor(self.b.nodes[2], self.b.nodes[3], self.resistance);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        let old_state = self.powered_state;
        self.powered_state = self.b.volts[0] - self.b.volts[1] > 2.5;
        if old_state != self.powered_state {
            self.last_transition = cx.t;
        }
        let delay = if self.powered_state {
            self.on_delay
        } else {
            self.off_delay
        };
        if cx.t > self.last_transition + delay {
            self.on_state = self.powered_state;
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let v = [
            self.b.volts[0],
            self.b.volts[1],
            self.b.volts[2],
            self.b.volts[3],
        ];
        self.chip.pins[0].current = -(v[0] - v[1]) / VIN_RESISTANCE;
        self.chip.pins[2].current = -(v[2] - v[3]) / self.resistance;
        self.chip.pins[1].current = -self.chip.pins[0].current;
        self.chip.pins[3].current = -self.chip.pins[2].current;
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &v, hl);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        let v = self.b.volts.clone();
        self.chip.get_info("time delay relay", &v, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("On Delay (s)", self.on_delay)),
            1 => Some(EditInfo::value("Off Delay (s)", self.off_delay)),
            2 => Some(EditInfo::value("On Resistance (ohms)", self.on_resistance)),
            3 => Some(EditInfo::value("Off Resistance (ohms)", self.off_resistance)),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (0, EditValue::Num(x)) => self.on_delay = *x,
            (1, EditValue::Num(x)) => self.off_delay = *x,
            (2, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.on_resistance = *x;
                }
            }
            (3, EditValue::Num(x)) => {
                if *x > 0.0 {
                    self.off_resistance = *x;
                }
            }
            _ => {}
        }
        false
    }
}
