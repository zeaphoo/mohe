//! Diode companion model + DiodeElm/ZenerElm/LedElm,
//! port of Diode.java, DiodeElm.java, ZenerElm.java, LEDElm.java.

use super::models::{DiodeModel, ModelRegistry, DIODE_VT};
use super::{
    draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm,
};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, interp_point_off, Pt};

pub const FLAG_FWDROP: u32 = 1;
pub const FLAG_MODEL: u32 = 2;

const VZCOEF: f64 = 1.0 / DIODE_VT;

// embeddable diode model (series resistance handled by DiodeElm)
pub struct Diode {
    pub nodes: [usize; 2],
    pub vscale: f64,
    pub vdcoef: f64,
    pub leakage: f64,
    pub zvoltage: f64,
    pub zoffset: f64,
    pub vcrit: f64,
    pub vzcrit: f64,
    pub lastvoltdiff: f64,
}

impl Diode {
    pub fn new() -> Self {
        Diode {
            nodes: [0, 0],
            vscale: 0.0,
            vdcoef: 0.0,
            leakage: 0.0,
            zvoltage: 0.0,
            zoffset: 0.0,
            vcrit: 0.0,
            vzcrit: 0.0,
            lastvoltdiff: 0.0,
        }
    }

    pub fn setup(&mut self, model: &DiodeModel) {
        self.leakage = model.saturation_current;
        self.zvoltage = model.breakdown_voltage;
        self.vscale = model.vscale;
        self.vdcoef = model.vdcoef;
        // critical voltage for limiting; current is vscale/sqrt(2) there
        self.vcrit = self.vscale * (self.vscale / (2.0f64.sqrt() * self.leakage)).ln();
        self.vzcrit = DIODE_VT * (DIODE_VT / (2.0f64.sqrt() * self.leakage)).ln();
        if self.zvoltage == 0.0 {
            self.zoffset = 0.0;
        } else {
            // offset which gives 5mA at zvoltage
            let i = -0.005;
            self.zoffset = self.zvoltage - (-(1.0 + i / self.leakage)).ln() / VZCOEF;
        }
    }

    pub fn setup_for_default_model(&mut self) {
        let m = DiodeModel::new(1.7143528192808883e-7, 0.0, 2.0, 0.0);
        self.setup(&m);
    }

    pub fn reset(&mut self) {
        self.lastvoltdiff = 0.0;
    }

    pub fn limit_step(&mut self, vnew: f64, vold: f64, converged: &mut bool) -> f64 {
        let mut vnew = vnew;
        // check new voltage; has current changed by factor of e^2?
        if vnew > self.vcrit && (vnew - vold).abs() > self.vscale + self.vscale {
            if vold > 0.0 {
                let arg = 1.0 + (vnew - vold) / self.vscale;
                if arg > 0.0 {
                    vnew = vold + self.vscale * arg.ln();
                } else {
                    vnew = self.vcrit;
                }
            } else {
                vnew = self.vscale * (vnew / self.vscale).ln();
            }
            *converged = false;
        } else if vnew < 0.0 && self.zoffset != 0.0 {
            // Zener breakdown: translate and use steeper exponential
            let mut vn = -vnew - self.zoffset;
            let vo = -vold - self.zoffset;
            if vn > self.vzcrit && (vn - vo).abs() > DIODE_VT + DIODE_VT {
                if vo > 0.0 {
                    let arg = 1.0 + (vn - vo) / DIODE_VT;
                    if arg > 0.0 {
                        vn = vo + DIODE_VT * arg.ln();
                    } else {
                        vn = self.vzcrit;
                    }
                } else {
                    vn = DIODE_VT * (vn / DIODE_VT).ln();
                }
                *converged = false;
            }
            vnew = -(vn + self.zoffset);
        }
        vnew
    }

    pub fn stamp(&mut self, cx: &mut Cx, n0: usize, n1: usize) {
        self.nodes = [n0, n1];
        cx.stamp_non_linear(n0);
        cx.stamp_non_linear(n1);
    }

    pub fn do_step(&mut self, cx: &mut Cx, volt_diff: f64) {
        if (volt_diff - self.lastvoltdiff).abs() > 0.01 {
            cx.converged = false;
        }
        let volt_diff = self.limit_step(volt_diff, self.lastvoltdiff, &mut cx.converged);
        self.lastvoltdiff = volt_diff;

        // tiny conductance in parallel with each P-N junction to prevent singular matrix
        let mut gmin = self.leakage * 0.01;
        if cx.sub_iterations > 100 {
            // trouble converging: gradually add conductance
            gmin = (-9.0 * 10.0f64.ln() * (1.0 - cx.sub_iterations as f64 / 3000.0)).exp();
            if gmin > 0.1 {
                gmin = 0.1;
            }
        }

        let (n0, n1) = (self.nodes[0], self.nodes[1]);
        if volt_diff >= 0.0 || self.zvoltage == 0.0 {
            // regular diode or forward-biased zener
            let eval = (volt_diff * self.vdcoef).exp();
            let geq = self.vdcoef * self.leakage * eval + gmin;
            let nc = (eval - 1.0) * self.leakage - geq * volt_diff;
            cx.stamp_conductance(n0, n1, geq);
            cx.stamp_current_source(n0, n1, nc);
        } else {
            // reverse-biased Zener breakdown
            let geq = self.leakage
                * (self.vdcoef * (volt_diff * self.vdcoef).exp()
                    + VZCOEF * ((-volt_diff - self.zoffset) * VZCOEF).exp())
                + gmin;
            let nc = self.leakage
                * ((volt_diff * self.vdcoef).exp()
                    - ((-volt_diff - self.zoffset) * VZCOEF).exp()
                    - 1.0)
                + geq * (-volt_diff);
            cx.stamp_conductance(n0, n1, geq);
            cx.stamp_current_source(n0, n1, nc);
        }
    }

    pub fn calculate_current(&self, volt_diff: f64) -> f64 {
        if volt_diff >= 0.0 || self.zvoltage == 0.0 {
            self.leakage * ((volt_diff * self.vdcoef).exp() - 1.0)
        } else {
            self.leakage
                * ((volt_diff * self.vdcoef).exp()
                    - ((-volt_diff - self.zoffset) * VZCOEF).exp()
                    - 1.0)
        }
    }
}

pub struct DiodeElm {
    pub b: ElmBase,
    pub model_name: String,
    pub model: DiodeModel,
    pub diode: Diode,
    pub has_resistance: bool,
    pub diode_end_node: usize,
    poly: Vec<Pt>,
    cathode: (Pt, Pt),
}

impl DiodeElm {
    pub fn new(x: i32, y: i32, models: &mut ModelRegistry) -> Self {
        let model = models.get_diode("default");
        let mut e = DiodeElm::with_model(x, y, 0, model);
        e.setup(models);
        e
    }

    fn with_model(x: i32, y: i32, flags: u32, model: DiodeModel) -> Self {
        DiodeElm {
            b: ElmBase::new(x, y, flags, 2),
            model_name: model.name.clone(),
            model,
            diode: Diode::new(),
            has_resistance: false,
            diode_end_node: 1,
            poly: Vec::new(),
            cathode: (Pt::new(0, 0), Pt::new(0, 0)),
        }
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
        let defaultdrop = 0.805904783;
        let mut model_name = "default".to_string();
        let mut model: Option<DiodeModel> = None;
        if f & FLAG_MODEL != 0 {
            model_name = crate::dump::unescape(toks.next_str().unwrap_or(""));
        } else if f & FLAG_FWDROP != 0 {
            let fwdrop = toks.next_f64().unwrap_or(defaultdrop);
            let m = models.get_diode_with_parameters(fwdrop, 0.0);
            model_name = m.name.clone();
            model = Some(m);
        }
        let mut e = DiodeElm::with_model(x, y, f, model.unwrap_or_else(|| models.get_diode(&model_name)));
        e.model_name = model_name;
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 2);
        e.setup(models);
        e
    }

    pub fn setup(&mut self, models: &mut ModelRegistry) {
        self.model = models.get_diode_or_copy(&self.model_name.clone(), Some(&self.model));
        self.model_name = self.model.name.clone();
        self.diode.setup(&self.model);
        self.has_resistance = self.model.series_resistance > 0.0;
        self.diode_end_node = if self.has_resistance { 2 } else { 1 };
        let n = 2 + if self.has_resistance { 1 } else { 0 };
        self.b.alloc_nodes(n);
    }

    fn draw_diode(&mut self, g: &mut DrawCtx) {
        let hs = 8.0;
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, hs);
        let (v1, v2) = (self.b.volts[0], self.b.volts[1]);
        self.draw_2_leads(g);
        // draw arrow thingy
        self.set_voltage_color(g, v1);
        self.set_power_color(g);
        let poly = self.poly.clone();
        g.g.fill_polygon(&poly);
        // draw thing arrow is pointing to
        self.set_voltage_color(g, v2);
        self.set_power_color(g);
        draw_thick_line(g, self.cathode.0, self.cathode.1);
    }
}

impl CircuitElm for DiodeElm {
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
        ElmKind::Diode
    }
    fn dump_type(&self) -> u32 {
        b'd' as u32
    }
    fn default_flags(&self) -> u32 {
        FLAG_MODEL
    }
    // Java dump() does flags |= FLAG_MODEL before writing
    fn dump_flags(&self) -> u32 {
        self.b.flags | FLAG_MODEL
    }
    fn dump_extra(&self) -> String {
        crate::dump::escape(&self.model_name)
    }
    fn dump_model(&mut self, _models: &mut ModelRegistry) -> Option<String> {
        if self.model.built_in || self.model.dumped {
            return None;
        }
        Some(self.model.dump())
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn internal_node_count(&self) -> usize {
        if self.has_resistance {
            1
        } else {
            0
        }
    }
    fn update_models(&mut self) {
        self.diode.setup(&self.model.clone());
        self.has_resistance = self.model.series_resistance > 0.0;
        self.diode_end_node = if self.has_resistance { 2 } else { 1 };
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.b.calc_leads(16.0);
        let hs = 8.0;
        let (l1, l2) = (self.b.lead1, self.b.lead2);
        let (pa0, pa1) = interp_point2(l1, l2, 0.0, hs);
        self.cathode = interp_point2(l1, l2, 1.0, hs);
        self.poly = vec![pa0, pa1, l2];
    }

    fn reset(&mut self) {
        self.diode.reset();
        self.b.volts.fill(0.0);
        self.b.cur_count = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let nodes = self.b.nodes.clone();
        if self.has_resistance {
            // diode from node 0 to internal node, resistor from internal to node 1
            self.diode.stamp(cx, nodes[0], nodes[2]);
            cx.stamp_resistor(nodes[1], nodes[2], self.model.series_resistance);
        } else {
            self.diode.stamp(cx, nodes[0], nodes[1]);
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let vd = self.b.volts[0] - self.b.volts[self.diode_end_node];
        self.diode.do_step(cx, vd);
    }

    fn calculate_current(&mut self) {
        let vd = self.b.volts[0] - self.b.volts[self.diode_end_node];
        self.b.current = self.diode.calculate_current(vd);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        // stop for huge currents that make simulator act weird
        if self.b.current.abs() > 1e12 {
            cx.stop("max current exceeded");
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.draw_diode(g);
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        if self.model.old_style {
            arr.push("diode".to_string());
        } else {
            arr.push(format!("diode ({})", self.model_name));
        }
        arr.push(format!(
            "I = {}",
            crate::unitfmt::get_current_text(self.get_current())
        ));
        arr.push(format!(
            "Vd = {}",
            crate::unitfmt::get_voltage_text(self.get_voltage_diff())
        ));
        arr.push(format!(
            "P = {}",
            super::get_unit_text(self.get_power(), "W")
        ));
        if self.model.old_style {
            arr.push(format!(
                "Vf = {}",
                crate::unitfmt::get_voltage_text(self.model.fwdrop)
            ));
        }
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::info(format!("Model: {}", self.model_name)))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, _n: usize, _v: &EditValue) -> bool {
        false
    }
}

pub struct ZenerElm {
    pub d: DiodeElm,
    wing: (Pt, Pt),
}

impl ZenerElm {
    pub fn new(x: i32, y: i32, models: &mut ModelRegistry) -> Self {
        let model = models.get_diode("default-zener");
        let mut d = DiodeElm::with_model(x, y, 0, model);
        d.setup(models);
        ZenerElm {
            d,
            wing: (Pt::new(0, 0), Pt::new(0, 0)),
        }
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
        let mut d = DiodeElm::from_dump(x, y, x2, y2, f, toks, models);
        if f & FLAG_MODEL == 0 {
            if let Some(zvoltage) = toks.next_f64() {
                let fwdrop = d.model.fwdrop;
                let m = models.get_diode_with_parameters(fwdrop, zvoltage);
                d.model_name = m.name.clone();
                d.model = m;
            }
        }
        d.setup(models);
        let mut e = ZenerElm {
            d,
            wing: (Pt::new(0, 0), Pt::new(0, 0)),
        };
        e.set_points();
        e
    }
}

impl CircuitElm for ZenerElm {
    fn base(&self) -> &ElmBase {
        &self.d.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.d.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Zener
    }
    fn dump_type(&self) -> u32 {
        b'z' as u32
    }
    fn default_flags(&self) -> u32 {
        FLAG_MODEL
    }
    fn dump_flags(&self) -> u32 {
        self.d.b.flags | FLAG_MODEL
    }
    fn dump_extra(&self) -> String {
        self.d.dump_extra()
    }
    fn dump_model(&mut self, models: &mut ModelRegistry) -> Option<String> {
        self.d.dump_model(models)
    }
    fn non_linear(&self) -> bool {
        true
    }
    fn internal_node_count(&self) -> usize {
        self.d.internal_node_count()
    }
    fn update_models(&mut self) {
        self.d.update_models();
    }

    fn set_points(&mut self) {
        self.d.set_points();
        let hs = 8.0;
        let (c0, c1) = self.d.cathode;
        self.wing = (
            interp_point_off(c0, c1, -0.2, -hs),
            interp_point_off(c1, c0, -0.2, -hs),
        );
    }

    fn reset(&mut self) {
        self.d.reset();
    }
    fn stamp(&mut self, cx: &mut Cx) {
        self.d.stamp(cx);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.d.do_step(cx);
    }
    fn calculate_current(&mut self) {
        self.d.calculate_current();
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        self.d.step_finished(cx);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let hs = 8.0;
        let (p1, p2) = (self.d.b.point1, self.d.b.point2);
        self.d.b.set_bbox_w(p1, p2, hs);
        let (v1, v2) = (self.d.b.volts[0], self.d.b.volts[1]);
        self.d.draw_2_leads(g);
        self.set_power_color(g);
        self.set_voltage_color(g, v1);
        let poly = self.d.poly.clone();
        g.g.fill_polygon(&poly);
        self.set_voltage_color(g, v2);
        draw_thick_line(g, self.d.cathode.0, self.d.cathode.1);
        // wings on cathode
        draw_thick_line(g, self.wing.0, self.d.cathode.0);
        draw_thick_line(g, self.wing.1, self.d.cathode.1);
        self.do_dots(g);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.d.get_info(arr);
        arr[0] = "Zener diode".to_string();
        arr.push(format!(
            "Vz = {}",
            crate::unitfmt::get_voltage_text(self.d.model.breakdown_voltage)
        ));
    }
    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.d.get_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.d.set_edit_value(n, v)
    }
}

pub struct LedElm {
    pub d: DiodeElm,
    pub color_r: f64,
    pub color_g: f64,
    pub color_b: f64,
    pub max_brightness_current: f64,
    led_lead1: Pt,
    led_lead2: Pt,
    led_center: Pt,
}

impl LedElm {
    pub fn new(x: i32, y: i32, models: &mut ModelRegistry) -> Self {
        let model = models.get_diode("default-led");
        let mut d = DiodeElm::with_model(x, y, 0, model);
        d.setup(models);
        LedElm {
            d,
            color_r: 1.0,
            color_g: 0.0,
            color_b: 0.0,
            max_brightness_current: 0.01,
            led_lead1: Pt::new(0, 0),
            led_lead2: Pt::new(0, 0),
            led_center: Pt::new(0, 0),
        }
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
        let mut d = DiodeElm::from_dump(x, y, x2, y2, f, toks, models);
        if f & (FLAG_MODEL | FLAG_FWDROP) == 0 {
            let m = models.get_diode_with_parameters(2.1024259, 0.0);
            d.model_name = m.name.clone();
            d.model = m;
            d.setup(models);
        }
        let mut e = LedElm {
            color_r: toks.next_f64().unwrap_or(1.0),
            color_g: toks.next_f64().unwrap_or(0.0),
            color_b: toks.next_f64().unwrap_or(0.0),
            max_brightness_current: 0.01,
            d,
            led_lead1: Pt::new(0, 0),
            led_lead2: Pt::new(0, 0),
            led_center: Pt::new(0, 0),
        };
        e.max_brightness_current = toks.next_f64().unwrap_or(0.01);
        e.set_points();
        e
    }
}

impl CircuitElm for LedElm {
    fn base(&self) -> &ElmBase {
        &self.d.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.d.b
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Led
    }
    fn dump_type(&self) -> u32 {
        162
    }
    fn default_flags(&self) -> u32 {
        FLAG_MODEL
    }
    fn dump_flags(&self) -> u32 {
        self.d.b.flags | FLAG_MODEL
    }
    fn dump_extra(&self) -> String {
        use crate::dump::fmt_f64;
        format!(
            "{} {} {} {} {}",
            self.d.dump_extra(),
            fmt_f64(self.color_r),
            fmt_f64(self.color_g),
            fmt_f64(self.color_b),
            fmt_f64(self.max_brightness_current)
        )
    }
    fn dump_model(&mut self, models: &mut ModelRegistry) -> Option<String> {
        self.d.dump_model(models)
    }
    fn non_linear(&self) -> bool {
        true
    }
    fn internal_node_count(&self) -> usize {
        self.d.internal_node_count()
    }
    fn update_models(&mut self) {
        self.d.update_models();
    }

    fn set_points(&mut self) {
        self.d.set_points();
        let cr = 12.0;
        let (p1, p2) = (self.d.b.point1, self.d.b.point2);
        self.led_lead1 = interp_point(p1, p2, 0.5 - cr / self.d.b.dn);
        self.led_lead2 = interp_point(p1, p2, 0.5 + cr / self.d.b.dn);
        self.led_center = interp_point(p1, p2, 0.5);
    }

    fn reset(&mut self) {
        self.d.reset();
    }
    fn stamp(&mut self, cx: &mut Cx) {
        self.d.stamp(cx);
    }
    fn do_step(&mut self, cx: &mut Cx) {
        self.d.do_step(cx);
    }
    fn calculate_current(&mut self) {
        self.d.calculate_current();
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        self.d.step_finished(cx);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        if self.needs_highlight() || g.drag_elm_active {
            self.d.draw(g);
            return;
        }
        let (p1, p2) = (self.d.b.point1, self.d.b.point2);
        self.set_voltage_color(g, self.d.b.volts[0]);
        draw_thick_line(g, p1, self.led_lead1);
        self.set_voltage_color(g, self.d.b.volts[1]);
        draw_thick_line(g, self.led_lead2, p2);
        g.g.set_color(Color::GRAY);
        let cr = 12.0;
        super::draw_thick_circle(g, self.led_center.x, self.led_center.y, cr);
        let cr = cr - 4.0;
        let mut w = self.d.b.current / self.max_brightness_current;
        if w > 0.0 {
            w = 255.0 * (1.0 + 0.2 * w.ln());
        }
        if w > 255.0 {
            w = 255.0;
        }
        if w < 0.0 {
            w = 0.0;
        }
        let cc = Color::new(
            (self.color_r * w) as u8,
            (self.color_g * w) as u8,
            (self.color_b * w) as u8,
        );
        g.g.set_color(cc);
        g.g.fill_oval(
            self.led_center.x - cr as i32,
            self.led_center.y - cr as i32,
            cr as i32 * 2,
            cr as i32 * 2,
        );
        self.set_voltage_color(g, self.d.b.volts[0]);
        self.set_power_color(g);
        let poly = self.d.poly.clone();
        g.g.fill_polygon(&poly);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.d.get_info(arr);
        arr[0] = "LED".to_string();
    }
    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        self.d.get_edit_info(n)
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        self.d.set_edit_value(n, v)
    }
}
