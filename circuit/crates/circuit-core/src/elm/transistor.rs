//! TransistorElm, port of TransistorElm.java (Gummel-Poon model from Spice 3f5 bjtload).

use super::models::{ModelRegistry, TransistorModel, DIODE_VT};
use super::{calc_arrow, draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, interp_point2, interp_point_off, Pt};
use crate::unitfmt::{get_current_text, get_voltage_text};

pub const FLAG_FLIP: u32 = 1;

pub struct TransistorElm {
    pub b: ElmBase,
    pub pnp: i32, // 1 = NPN, -1 = PNP
    pub beta: f64,
    pub model_name: String,
    pub model: TransistorModel,
    gmin: f64,
    vcrit: f64,
    lastvbc: f64,
    lastvbe: f64,
    pub ic: f64,
    pub ie: f64,
    pub ib: f64,
    curcount_c: f64,
    curcount_e: f64,
    curcount_b: f64,
    coll: (Pt, Pt),
    emit: (Pt, Pt),
    base: Pt,
    rect_poly: Vec<Pt>,
    arrow_poly: Vec<Pt>,
}

impl TransistorElm {
    pub fn new(x: i32, y: i32, pnp_flag: bool, models: &mut ModelRegistry) -> Self {
        let mut e = TransistorElm::blank(x, y, if pnp_flag { -1 } else { 1 }, "default");
        e.setup(models);
        e
    }

    fn blank(x: i32, y: i32, pnp: i32, model_name: &str) -> Self {
        let mut b = ElmBase::new(x, y, 0, 3);
        b.no_diagonal = true;
        TransistorElm {
            b,
            pnp,
            beta: 100.0,
            model_name: model_name.to_string(),
            model: TransistorModel::new(1e-13),
            gmin: 0.0,
            vcrit: 0.0,
            lastvbc: 0.0,
            lastvbe: 0.0,
            ic: 0.0,
            ie: 0.0,
            ib: 0.0,
            curcount_c: 0.0,
            curcount_e: 0.0,
            curcount_b: 0.0,
            coll: (Pt::new(0, 0), Pt::new(0, 0)),
            emit: (Pt::new(0, 0), Pt::new(0, 0)),
            base: Pt::new(0, 0),
            rect_poly: Vec::new(),
            arrow_poly: Vec::new(),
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
        let pnp = toks.next_i32().unwrap_or(1);
        let mut e = TransistorElm::blank(x, y, pnp, "default");
        let mut lastvbe = 0.0;
        let mut lastvbc = 0.0;
        let mut model_name = "default".to_string();
        if let (Some(vbe), Some(vbc)) = (toks.next_f64(), toks.next_f64()) {
            lastvbe = vbe;
            lastvbc = vbc;
            e.beta = toks.next_f64().unwrap_or(100.0);
            let name = crate::dump::unescape(toks.next_str().unwrap_or(""));
            if !name.is_empty() {
                model_name = name;
            }
        }
        e.lastvbe = lastvbe;
        e.lastvbc = lastvbc;
        e.model_name = model_name;
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 3);
        e.b.no_diagonal = true;
        // Java: volts[0]=0; volts[1]=-lastvbe; volts[2]=-lastvbc
        e.b.volts = vec![0.0, -lastvbe, -lastvbc];
        e.setup(models);
        e
    }

    pub fn setup(&mut self, models: &mut ModelRegistry) {
        let name = self.model_name.clone();
        self.model = models.get_transistor_or_copy(&name, Some(&self.model));
        self.model_name = self.model.name.clone();
        self.vcrit = DIODE_VT * (DIODE_VT / (2.0f64.sqrt() * self.model.sat_cur)).ln();
        self.b.no_diagonal = true;
    }

    fn limit_step(&mut self, vnew: f64, vold: f64, converged: &mut bool) -> f64 {
        let mut vnew = vnew;
        if vnew > self.vcrit && (vnew - vold).abs() > DIODE_VT + DIODE_VT {
            if vold > 0.0 {
                let arg = 1.0 + (vnew - vold) / DIODE_VT;
                if arg > 0.0 {
                    vnew = vold + DIODE_VT * arg.ln();
                } else {
                    vnew = self.vcrit;
                }
            } else {
                vnew = DIODE_VT * (vnew / DIODE_VT).ln();
            }
            *converged = false;
        }
        vnew
    }
}

impl CircuitElm for TransistorElm {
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
        if self.pnp == -1 {
            ElmKind::PTransistor
        } else {
            ElmKind::NTransistor
        }
    }
    fn dump_type(&self) -> u32 {
        b't' as u32
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {} {} {}",
            self.pnp,
            self.b.volts[0] - self.b.volts[1],
            self.b.volts[0] - self.b.volts[2],
            self.beta,
            crate::dump::escape(&self.model_name)
        )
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
    fn post_count(&self) -> usize {
        3
    }
    fn update_models(&mut self) {
        // Java updateModels() calls setup(); registry lookup done by app
        self.vcrit = DIODE_VT * (DIODE_VT / (2.0f64.sqrt() * self.model.sat_cur)).ln();
    }

    fn reset(&mut self) {
        self.b.volts.fill(0.0);
        self.lastvbc = 0.0;
        self.lastvbe = 0.0;
        self.curcount_c = 0.0;
        self.curcount_e = 0.0;
        self.curcount_b = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        for i in 0..3 {
            cx.stamp_non_linear(self.b.nodes[i]);
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let mut vbc = self.pnp as f64 * (self.b.volts[0] - self.b.volts[1]); // typically negative
        let mut vbe = self.pnp as f64 * (self.b.volts[0] - self.b.volts[2]); // typically positive
        if (vbc - self.lastvbc).abs() > 0.01 || (vbe - self.lastvbe).abs() > 0.01 {
            cx.converged = false;
        }

        // tiny conductance in parallel with each P-N junction to prevent singular matrix
        self.gmin = 1e-12;
        if cx.sub_iterations > 100 {
            self.gmin = (-9.0 * 10.0f64.ln() * (1.0 - cx.sub_iterations as f64 / 300.0)).exp();
            if self.gmin > 0.1 {
                self.gmin = 0.1;
            }
        }

        vbc = self.limit_step(vbc, self.lastvbc, &mut cx.converged);
        vbe = self.limit_step(vbe, self.lastvbe, &mut cx.converged);
        self.lastvbc = vbc;
        self.lastvbe = vbe;

        // dc model parameters (from Spice 3f5, bjtload.c)
        let csat = self.model.sat_cur;
        let oik = self.model.inv_roll_off_f;
        let c2 = self.model.be_leak_cur;
        let vte = self.model.leak_be_emission_coeff * DIODE_VT;
        let oikr = self.model.inv_roll_off_r;
        let c4 = self.model.bc_leak_cur;
        let vtc = self.model.leak_bc_emission_coeff * DIODE_VT;

        let mut vtn = DIODE_VT * self.model.emission_coeff_f;
        let (cbe, gbe, cben, gben);
        if vbe > -5.0 * vtn {
            let evbe = (vbe / vtn).exp();
            cbe = csat * (evbe - 1.0) + self.gmin * vbe;
            gbe = csat * evbe / vtn + self.gmin;
            if c2 == 0.0 {
                cben = 0.0;
                gben = 0.0;
            } else {
                let evben = (vbe / vte).exp();
                cben = c2 * (evben - 1.0);
                gben = c2 * evben / vte;
            }
        } else {
            gbe = -csat / vbe + self.gmin;
            cbe = gbe * vbe;
            gben = -c2 / vbe;
            cben = gben * vbe;
        }
        vtn = DIODE_VT * self.model.emission_coeff_r;
        let (cbc, gbc, cbcn, gbcn);
        if vbc > -5.0 * vtn {
            let evbc = (vbc / vtn).exp();
            cbc = csat * (evbc - 1.0) + self.gmin * vbc;
            gbc = csat * evbc / vtn + self.gmin;
            if c4 == 0.0 {
                cbcn = 0.0;
                gbcn = 0.0;
            } else {
                let evbcn = (vbc / vtc).exp();
                cbcn = c4 * (evbcn - 1.0);
                gbcn = c4 * evbcn / vtc;
            }
        } else {
            gbc = -csat / vbc + self.gmin;
            cbc = gbc * vbc;
            gbcn = -c4 / vbc;
            cbcn = gbcn * vbc;
        }

        // base charge terms
        let q1 = 1.0 / (1.0
            - self.model.inv_early_volt_f * vbc
            - self.model.inv_early_volt_r * vbe);
        let (qb, dqbdve, dqbdvc);
        if oik == 0.0 && oikr == 0.0 {
            qb = q1;
            dqbdve = q1 * qb * self.model.inv_early_volt_r;
            dqbdvc = q1 * qb * self.model.inv_early_volt_f;
        } else {
            let q2 = oik * cbe + oikr * cbc;
            let arg = (1.0 + 4.0 * q2).max(0.0);
            let mut sqarg = 1.0;
            if arg != 0.0 {
                sqarg = arg.sqrt();
            }
            qb = q1 * (1.0 + sqarg) / 2.0;
            dqbdve = q1 * (qb * self.model.inv_early_volt_r + oik * gbe / sqarg);
            dqbdvc = q1 * (qb * self.model.inv_early_volt_f + oikr * gbc / sqarg);
        }

        let cex = cbe;
        let gex = gbe;
        // dc incremental conductances
        let cc = (cex - cbc) / qb - cbc / self.model.beta_r - cbcn;
        let cb = cbe / self.beta + cben + cbc / self.model.beta_r + cbcn;

        // currents
        self.ic = self.pnp as f64 * cc;
        self.ib = self.pnp as f64 * cb;
        self.ie = self.pnp as f64 * (-cc - cb);

        let gpi = gbe / self.beta + gben;
        let gmu = gbc / self.model.beta_r + gbcn;
        let go = (gbc + (cex - cbc) * dqbdvc / qb) / qb;
        let gm = (gex - (cex - cbc) * dqbdve / qb) / qb - go;

        let ceqbe = self.pnp as f64 * (cc + cb - vbe * (gm + go + gpi) + vbc * go);
        let ceqbc = self.pnp as f64 * (-cc + vbe * (gm + go) - vbc * (gmu + go));

        // stamp matrix: node 0 = base, 1 = collector, 2 = emitter
        let (n0, n1, n2) = (self.b.nodes[0], self.b.nodes[1], self.b.nodes[2]);
        cx.stamp_matrix(n1, n1, gmu + go);
        cx.stamp_matrix(n1, n0, -gmu + gm);
        cx.stamp_matrix(n1, n2, -gm - go);
        cx.stamp_matrix(n0, n0, gpi + gmu);
        cx.stamp_matrix(n0, n2, -gpi);
        cx.stamp_matrix(n0, n1, -gmu);
        cx.stamp_matrix(n2, n0, -gpi - gm);
        cx.stamp_matrix(n2, n1, -go);
        cx.stamp_matrix(n2, n2, gpi + gm + go);

        // load current excitation vector (right side)
        cx.stamp_right_side(n0, -ceqbe - ceqbc);
        cx.stamp_right_side(n1, ceqbc);
        cx.stamp_right_side(n2, ceqbe);
    }

    fn get_power(&self) -> f64 {
        let v = &self.b.volts;
        (v[0] - v[2]) * self.ib + (v[1] - v[2]) * self.ic
    }

    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 {
            -self.ib
        } else if n == 1 {
            -self.ic
        } else {
            -self.ie
        }
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        if self.ic.abs() > 1e12 || self.ib.abs() > 1e12 {
            cx.stop("max current exceeded");
        }
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let hs = 16.0;
        let mut dsign = self.b.dsign;
        if self.b.flags & FLAG_FLIP != 0 {
            dsign = -dsign;
        }
        let hs2 = hs * dsign as f64 * self.pnp as f64;
        let (p1, p2) = (self.b.point1, self.b.point2);
        let dn = self.b.dn;
        // collector/emitter posts
        (self.coll.0, self.emit.0) = interp_point2(p1, p2, 1.0, hs2);
        // rectangle edges
        let (r0, r1) = interp_point2(p1, p2, 1.0 - 16.0 / dn, hs);
        let (r2, r3) = interp_point2(p1, p2, 1.0 - 13.0 / dn, hs);
        // where collector/emitter leads contact the rectangle
        (self.coll.1, self.emit.1) =
            interp_point2(p1, p2, 1.0 - 13.0 / dn, 6.0 * dsign as f64 * self.pnp as f64);
        // where base lead contacts the rectangle
        self.base = interp_point(p1, p2, 1.0 - 16.0 / dn);
        self.rect_poly = vec![r0, r2, r3, r1];
        self.arrow_poly = if self.pnp == 1 {
            calc_arrow(self.emit.1, self.emit.0, 8.0, 4.0)
        } else {
            let pt = interp_point_off(
                p1,
                p2,
                1.0 - 11.0 / dn,
                -5.0 * dsign as f64 * self.pnp as f64,
            );
            calc_arrow(self.emit.0, pt, 8.0, 4.0)
        };
    }

    fn get_post(&self, n: usize) -> Pt {
        if n == 0 {
            self.b.point1
        } else if n == 1 {
            self.coll.0
        } else {
            self.emit.0
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 16.0);
        let v = [self.b.volts[0], self.b.volts[1], self.b.volts[2]];
        self.set_power_color(g);
        // collector
        self.set_voltage_color(g, v[1]);
        draw_thick_line(g, self.coll.0, self.coll.1);
        // emitter
        self.set_voltage_color(g, v[2]);
        draw_thick_line(g, self.emit.0, self.emit.1);
        // arrow
        g.g.set_color(Color::LIGHT_GRAY);
        let ap = self.arrow_poly.clone();
        g.g.fill_polygon(&ap);
        // base lead
        self.set_voltage_color(g, v[0]);
        if g.show_power {
            g.g.set_color(Color::GRAY);
        }
        draw_thick_line(g, p1, self.base);
        // current dots
        self.curcount_b = self.update_dot_count_cur(g, -self.ib, self.curcount_b);
        self.draw_dots(g, self.base, p1, self.curcount_b);
        self.curcount_c = self.update_dot_count_cur(g, -self.ic, self.curcount_c);
        self.draw_dots(g, self.coll.1, self.coll.0, self.curcount_c);
        self.curcount_e = self.update_dot_count_cur(g, -self.ie, self.curcount_e);
        self.draw_dots(g, self.emit.1, self.emit.0, self.curcount_e);
        // base rectangle
        self.set_voltage_color(g, v[0]);
        self.set_power_color(g);
        let rp = self.rect_poly.clone();
        g.g.fill_polygon(&rp);
        if (self.needs_highlight() || g.drag_elm_active) && self.b.dy == 0 {
            g.g.set_color(g.white_color());
            let ds = crate::geom::sign(self.b.dx);
            let sz = g.font_size;
            g.g.text("B", (self.base.x - 10 * ds) as f64, (self.base.y - 5) as f64, sz);
            g.g.text(
                "C",
                (self.coll.0.x - 3 + 9 * ds) as f64,
                (self.coll.0.y + 4) as f64,
                sz,
            );
            g.g.text(
                "E",
                (self.emit.0.x - 3 + 9 * ds) as f64,
                (self.emit.0.y + 4) as f64,
                sz,
            );
        }
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        let v = &self.b.volts;
        arr.push(format!(
            "transistor ({}) β={:.0}",
            if self.pnp == -1 { "PNP" } else { "NPN" },
            self.beta
        ));
        let vbc = v[0] - v[1];
        let vbe = v[0] - v[2];
        let vce = v[1] - v[2];
        let state = if vbc * self.pnp as f64 > 0.2 {
            if vbe * self.pnp as f64 > 0.2 {
                "saturation"
            } else {
                "reverse active"
            }
        } else if vbe * self.pnp as f64 > 0.2 {
            "fwd active"
        } else {
            "cutoff"
        };
        arr.push(state.to_string());
        arr.push(format!("Ic = {}", get_current_text(self.ic)));
        arr.push(format!("Ib = {}", get_current_text(self.ib)));
        arr.push(format!("Vbe = {}", get_voltage_text(vbe)));
        arr.push(format!("Vbc = {}", get_voltage_text(vbc)));
        arr.push(format!("Vce = {}", get_voltage_text(vce)));
        arr.push(format!(
            "P = {}",
            super::get_unit_text(self.get_power(), "W")
        ));
    }

    fn can_view_in_scope(&self) -> bool {
        true
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            let mut ei = EditInfo::value("Beta/hFE", self.beta);
            ei.no_sliders = true;
            Some(ei)
        } else if n == 1 {
            Some(EditInfo::checkbox(
                "Swap E/C",
                self.b.flags & FLAG_FLIP != 0,
            ))
        } else if n == 2 {
            Some(EditInfo::info(format!("Model: {}", self.model_name)))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Num(x) = v {
                if *x > 0.0 {
                    self.beta = *x;
                }
            }
        } else if n == 1 {
            if let EditValue::Bool(on) = v {
                if *on {
                    self.b.flags |= FLAG_FLIP;
                } else {
                    self.b.flags &= !FLAG_FLIP;
                }
                self.set_points();
            }
        }
        false
    }
}
