//! Diode/transistor model registries, port of DiodeModel.java / TransistorModel.java.

use std::collections::BTreeMap;

use crate::dump::{escape, fmt_f64, Toks};

pub const DIODE_VT: f64 = 0.025865; // electron thermal voltage at 27 C

#[derive(Clone, Debug)]
pub struct DiodeModel {
    pub name: String,
    pub flags: i32,
    pub saturation_current: f64,
    pub series_resistance: f64,
    pub emission_coefficient: f64,
    pub breakdown_voltage: f64,
    pub forward_current: f64,
    pub forward_voltage: f64,
    pub vscale: f64,
    pub vdcoef: f64,
    pub fwdrop: f64,
    pub dumped: bool,
    pub read_only: bool,
    pub built_in: bool,
    pub old_style: bool,
    pub description: Option<String>,
}

pub const DIODE_FLAGS_SIMPLE: i32 = 1;

impl DiodeModel {
    pub fn new(sc: f64, sr: f64, ec: f64, bv: f64) -> Self {
        let mut m = DiodeModel {
            name: String::new(),
            flags: 0,
            saturation_current: sc,
            series_resistance: sr,
            emission_coefficient: ec,
            breakdown_voltage: bv,
            forward_current: 0.0,
            forward_voltage: 0.0,
            vscale: 0.0,
            vdcoef: 0.0,
            fwdrop: 0.0,
            dumped: false,
            read_only: false,
            built_in: false,
            old_style: false,
            description: None,
        };
        m.update_model();
        m
    }

    pub fn update_model(&mut self) {
        self.vscale = self.emission_coefficient * DIODE_VT;
        self.vdcoef = 1.0 / self.vscale;
        self.fwdrop = (1.0 / self.saturation_current + 1.0).ln()
            * self.emission_coefficient
            * DIODE_VT;
    }

    pub fn is_simple(&self) -> bool {
        self.flags & DIODE_FLAGS_SIMPLE != 0
    }

    // Java dump(): "34 name flags sc sr ec bv fc"
    pub fn dump(&mut self) -> String {
        self.dumped = true;
        format!(
            "34 {} {} {} {} {} {} {}",
            escape(&self.name),
            self.flags,
            fmt_f64(self.saturation_current),
            fmt_f64(self.series_resistance),
            fmt_f64(self.emission_coefficient),
            fmt_f64(self.breakdown_voltage),
            fmt_f64(self.forward_current)
        )
    }

    fn undump(&mut self, st: &mut Toks) {
        self.flags = st.next_i32().unwrap_or(0);
        self.saturation_current = st.next_f64().unwrap_or(1e-14);
        self.series_resistance = st.next_f64().unwrap_or(0.0);
        self.emission_coefficient = st.next_f64().unwrap_or(1.0);
        self.breakdown_voltage = st.next_f64().unwrap_or(0.0);
        if let Some(fc) = st.next_f64() {
            self.forward_current = fc;
        }
        self.update_model();
    }
}

#[derive(Clone, Debug)]
pub struct TransistorModel {
    pub name: String,
    pub flags: i32,
    pub sat_cur: f64,
    pub inv_roll_off_f: f64,
    pub be_leak_cur: f64,
    pub leak_be_emission_coeff: f64,
    pub inv_roll_off_r: f64,
    pub bc_leak_cur: f64,
    pub leak_bc_emission_coeff: f64,
    pub emission_coeff_f: f64,
    pub emission_coeff_r: f64,
    pub inv_early_volt_f: f64,
    pub inv_early_volt_r: f64,
    pub beta_r: f64,
    pub dumped: bool,
    pub read_only: bool,
    pub built_in: bool,
}

impl TransistorModel {
    // Java TransistorModel(String d, double sc)
    pub fn new(sc: f64) -> Self {
        TransistorModel {
            name: String::new(),
            flags: 0,
            sat_cur: sc,
            inv_roll_off_f: 0.0,
            be_leak_cur: 0.0,
            leak_be_emission_coeff: 1.5,
            inv_roll_off_r: 0.0,
            bc_leak_cur: 0.0,
            leak_bc_emission_coeff: 2.0,
            emission_coeff_f: 1.0,
            emission_coeff_r: 1.0,
            inv_early_volt_f: 0.0,
            inv_early_volt_r: 0.0,
            beta_r: 1.0,
            dumped: false,
            read_only: false,
            built_in: false,
        }
    }

    fn undump(&mut self, st: &mut Toks) {
        self.flags = st.next_i32().unwrap_or(0);
        self.sat_cur = st.next_f64().unwrap_or(1e-13);
        self.inv_roll_off_f = st.next_f64().unwrap_or(0.0);
        self.be_leak_cur = st.next_f64().unwrap_or(0.0);
        self.leak_be_emission_coeff = st.next_f64().unwrap_or(1.5);
        self.inv_roll_off_r = st.next_f64().unwrap_or(0.0);
        self.bc_leak_cur = st.next_f64().unwrap_or(0.0);
        self.leak_bc_emission_coeff = st.next_f64().unwrap_or(2.0);
        self.emission_coeff_f = st.next_f64().unwrap_or(1.0);
        self.emission_coeff_r = st.next_f64().unwrap_or(1.0);
        self.inv_early_volt_f = st.next_f64().unwrap_or(0.0);
        self.inv_early_volt_r = st.next_f64().unwrap_or(0.0);
        self.beta_r = st.next_f64().unwrap_or(1.0);
    }

    pub fn dump(&mut self) -> String {
        self.dumped = true;
        format!(
            "32 {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            escape(&self.name),
            self.flags,
            fmt_f64(self.sat_cur),
            fmt_f64(self.inv_roll_off_f),
            fmt_f64(self.be_leak_cur),
            fmt_f64(self.leak_be_emission_coeff),
            fmt_f64(self.inv_roll_off_r),
            fmt_f64(self.bc_leak_cur),
            fmt_f64(self.leak_bc_emission_coeff),
            fmt_f64(self.emission_coeff_f),
            fmt_f64(self.emission_coeff_r),
            fmt_f64(self.inv_early_volt_f),
            fmt_f64(self.inv_early_volt_r),
            fmt_f64(self.beta_r)
        )
    }
}

pub struct ModelRegistry {
    pub diodes: BTreeMap<String, DiodeModel>,
    pub transistors: BTreeMap<String, TransistorModel>,
}

impl ModelRegistry {
    pub fn new() -> Self {
        let mut r = ModelRegistry {
            diodes: BTreeMap::new(),
            transistors: BTreeMap::new(),
        };
        r.add_default_diode("spice-default", DiodeModel::new(1e-14, 0.0, 1.0, 0.0), None);
        r.add_default_diode(
            "default",
            DiodeModel::new(1.7143528192808883e-7, 0.0, 2.0, 0.0),
            None,
        );
        r.add_default_diode(
            "default-zener",
            DiodeModel::new(1.7143528192808883e-7, 0.0, 2.0, 5.6),
            None,
        );
        r.add_default_diode(
            "old-default-led",
            DiodeModel::new(2.2349907006671927e-18, 0.0, 2.0, 0.0),
            None,
        );
        r.add_default_diode("default-led", DiodeModel::new(93.2e-12, 0.042, 3.73, 0.0), None);
        r.add_default_diode(
            "1N5711",
            DiodeModel::new(315e-9, 2.8, 2.03, 70.0),
            Some("Schottky"),
        );
        r.add_default_diode(
            "1N5712",
            DiodeModel::new(680e-12, 12.0, 1.003, 20.0),
            Some("Schottky"),
        );
        r.add_default_diode(
            "1N34",
            DiodeModel::new(200e-12, 84e-3, 2.19, 60.0),
            Some("germanium"),
        );
        r.add_default_diode(
            "1N4004",
            DiodeModel::new(18.8e-9, 28.6e-3, 2.0, 400.0),
            Some("general purpose"),
        );
        r.add_default_diode(
            "1N4148",
            DiodeModel::new(4.352e-9, 0.6458, 1.906, 75.0),
            Some("switching"),
        );

        // default transistor models (see TransistorModel.java)
        r.add_default_transistor("default", TransistorModel::new(1e-13));
        r.add_default_transistor("spice-default", TransistorModel::new(1e-16));
        r
    }

    fn add_default_diode(&mut self, name: &str, mut m: DiodeModel, desc: Option<&str>) {
        m.name = name.to_string();
        m.read_only = true;
        m.built_in = true;
        m.description = desc.map(|s| s.to_string());
        self.diodes.insert(name.to_string(), m);
    }
    fn add_default_transistor(&mut self, name: &str, mut m: TransistorModel) {
        m.name = name.to_string();
        m.read_only = true;
        m.built_in = true;
        self.transistors.insert(name.to_string(), m);
    }

    pub fn get_diode(&mut self, name: &str) -> DiodeModel {
        if let Some(m) = self.diodes.get(name) {
            return m.clone();
        }
        let mut m = DiodeModel::new(1e-14, 0.0, 1.0, 0.0);
        m.name = name.to_string();
        self.diodes.insert(name.to_string(), m.clone());
        m
    }

    // Java getModelWithNameOrCopy: fall back to a copy of oldmodel if name unknown
    pub fn get_diode_or_copy(&mut self, name: &str, old: Option<&DiodeModel>) -> DiodeModel {
        if let Some(m) = self.diodes.get(name) {
            return m.clone();
        }
        match old {
            None => self.get_diode("default"),
            Some(old) => {
                let mut m = old.clone();
                m.name = name.to_string();
                m.dumped = false;
                self.diodes.insert(name.to_string(), m.clone());
                m
            }
        }
    }

    // Java getModelWithParameters: backward-compat models named "fwdrop=..."
    pub fn get_diode_with_parameters(&mut self, fwdrop: f64, zvoltage: f64) -> DiodeModel {
        let emcoef = 2.0;
        for m in self.diodes.values() {
            if (m.fwdrop - fwdrop).abs() < 1e-8
                && m.series_resistance == 0.0
                && (m.breakdown_voltage - zvoltage).abs() < 1e-8
                && m.emission_coefficient == emcoef
            {
                return m.clone();
            }
        }
        let vscale = emcoef * DIODE_VT;
        let vdcoef = 1.0 / vscale;
        let leakage = 1.0 / ((fwdrop * vdcoef).exp() - 1.0);
        let mut name = format!("fwdrop={}", fwdrop);
        if zvoltage != 0.0 {
            name.push_str(&format!(" zvoltage={}", zvoltage));
        }
        if let Some(m) = self.diodes.get(&name) {
            return m.clone();
        }
        let mut m = DiodeModel::new(leakage, 0.0, emcoef, zvoltage);
        m.name = name.clone();
        m.read_only = true;
        m.old_style = true;
        self.diodes.insert(name, m.clone());
        m
    }

    pub fn undump_diode(&mut self, st: &mut Toks) {
        let name = crate::dump::unescape(st.next_str().unwrap_or(""));
        let mut m = self.get_diode(&name);
        m.undump(st);
        self.diodes.insert(name, m);
    }

    pub fn get_transistor(&mut self, name: &str) -> TransistorModel {
        if let Some(m) = self.transistors.get(name) {
            return m.clone();
        }
        let m = TransistorModel::new(1e-13);
        let mut m2 = m;
        m2.name = name.to_string();
        self.transistors.insert(name.to_string(), m2.clone());
        m2
    }

    // Java getModelWithNameOrCopy
    pub fn get_transistor_or_copy(
        &mut self,
        name: &str,
        old: Option<&TransistorModel>,
    ) -> TransistorModel {
        if let Some(m) = self.transistors.get(name) {
            return m.clone();
        }
        match old {
            None => self.get_transistor("default"),
            Some(old) => {
                let mut m = old.clone();
                m.name = name.to_string();
                m.dumped = false;
                self.transistors.insert(name.to_string(), m.clone());
                m
            }
        }
    }

    pub fn undump_transistor(&mut self, st: &mut Toks) {
        let name = crate::dump::unescape(st.next_str().unwrap_or(""));
        let mut m = self.get_transistor(&name);
        m.undump(st);
        self.transistors.insert(name, m);
    }

    // copy user-defined (non-builtin) models from another registry, e.g. when
    // pasting elements from a clipboard circuit
    pub fn merge_from(&mut self, other: &ModelRegistry) {
        for (name, m) in &other.diodes {
            if !m.built_in && !self.diodes.contains_key(name) {
                self.diodes.insert(name.clone(), m.clone());
            }
        }
        for (name, m) in &other.transistors {
            if !m.built_in && !self.transistors.contains_key(name) {
                self.transistors.insert(name.clone(), m.clone());
            }
        }
    }

    pub fn clear_dumped_flags(&mut self) {
        for m in self.diodes.values_mut() {
            m.dumped = false;
        }
        for m in self.transistors.values_mut() {
            m.dumped = false;
        }
    }
}
