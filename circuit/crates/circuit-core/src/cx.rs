//! Simulation context passed to element hooks (matrix + time state).

use crate::matrix::MatrixState;

pub struct Cx {
    pub matrix: MatrixState,
    // number of nodes including ground (Java nodeList.size())
    pub node_count: usize,
    pub t: f64,
    pub time_step: f64,
    pub min_time_step: f64,
    pub adjust_time_step: bool,
    pub converged: bool,
    pub sub_iterations: usize,
    pub circuit_non_linear: bool,
    pub stop_message: Option<String>,
    // find DC operating point mode (caps become resistors)
    pub dc_analysis: bool,
    rand_state: u64,
}

impl Cx {
    pub fn new() -> Self {
        Cx {
            matrix: MatrixState::new(0),
            node_count: 0,
            t: 0.0,
            time_step: 5e-6,
            min_time_step: 50e-12,
            adjust_time_step: false,
            converged: true,
            sub_iterations: 0,
            circuit_non_linear: false,
            stop_message: None,
            dc_analysis: false,
            rand_state: 88172645463325252,
        }
    }

    // Java CirSim.getrand: random int in [1, x]
    pub fn getrand(&mut self, x: usize) -> usize {
        let mut s = self.rand_state;
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        self.rand_state = s;
        (s.wrapping_mul(0x2545F4914F6CDD1D) % x as u64) as usize + 1
    }

    pub fn stop(&mut self, msg: &str) {
        if self.stop_message.is_none() {
            self.stop_message = Some(msg.to_string());
        }
    }

    pub fn stopped(&self) -> bool {
        self.stop_message.is_some()
    }

    // row index of voltage source vs in the full matrix
    pub fn vs_row(&self, vs: usize) -> usize {
        self.node_count + vs
    }

    pub fn stamp_matrix(&mut self, i: usize, j: usize, x: f64) {
        self.matrix.stamp_matrix(i, j, x);
    }

    pub fn stamp_right_side(&mut self, i: usize, x: f64) {
        self.matrix.stamp_right_side(i, x);
    }

    pub fn stamp_right_side_changes(&mut self, i: usize) {
        self.matrix.stamp_right_side_changes(i);
    }

    pub fn stamp_non_linear(&mut self, i: usize) {
        self.matrix.stamp_non_linear(i);
    }

    pub fn stamp_resistor(&mut self, n1: usize, n2: usize, r: f64) {
        let r0 = 1.0 / r;
        if r0.is_nan() || r0.is_infinite() {
            panic!("bad resistance {} {}", r, r0);
        }
        self.matrix.stamp_matrix(n1, n1, r0);
        self.matrix.stamp_matrix(n2, n2, r0);
        self.matrix.stamp_matrix(n1, n2, -r0);
        self.matrix.stamp_matrix(n2, n1, -r0);
    }

    pub fn stamp_conductance(&mut self, n1: usize, n2: usize, r0: f64) {
        self.matrix.stamp_matrix(n1, n1, r0);
        self.matrix.stamp_matrix(n2, n2, r0);
        self.matrix.stamp_matrix(n1, n2, -r0);
        self.matrix.stamp_matrix(n2, n1, -r0);
    }

    pub fn stamp_current_source(&mut self, n1: usize, n2: usize, i: f64) {
        self.matrix.stamp_right_side(n1, -i);
        self.matrix.stamp_right_side(n2, i);
    }

    // stamp independent voltage source #vs from n1 to n2, amount v
    pub fn stamp_voltage_source(&mut self, n1: usize, n2: usize, vs: usize, v: f64) {
        let vn = self.vs_row(vs);
        self.matrix.stamp_matrix(vn, n1, -1.0);
        self.matrix.stamp_matrix(vn, n2, 1.0);
        self.matrix.stamp_right_side(vn, v);
        self.matrix.stamp_matrix(n1, vn, 1.0);
        self.matrix.stamp_matrix(n2, vn, -1.0);
    }

    // voltage amount to be set later via update_voltage_source (doStep)
    pub fn stamp_voltage_source_var(&mut self, n1: usize, n2: usize, vs: usize) {
        let vn = self.vs_row(vs);
        self.matrix.stamp_matrix(vn, n1, -1.0);
        self.matrix.stamp_matrix(vn, n2, 1.0);
        self.matrix.stamp_right_side_changes(vn);
        self.matrix.stamp_matrix(n1, vn, 1.0);
        self.matrix.stamp_matrix(n2, vn, -1.0);
    }

    pub fn update_voltage_source(&mut self, _n1: usize, _n2: usize, vs: usize, v: f64) {
        let vn = self.vs_row(vs);
        self.matrix.stamp_right_side(vn, v);
    }

    // current from cn1 to cn2 equal to voltage from vn1 to vn2 divided by g
    pub fn stamp_vc_current_source(&mut self, cn1: usize, cn2: usize, vn1: usize, vn2: usize, g: f64) {
        self.matrix.stamp_matrix(cn1, vn1, g);
        self.matrix.stamp_matrix(cn2, vn2, g);
        self.matrix.stamp_matrix(cn1, vn2, -g);
        self.matrix.stamp_matrix(cn2, vn1, -g);
    }

    pub fn stamp_cccs(&mut self, n1: usize, n2: usize, vs: usize, gain: f64) {
        let vn = self.vs_row(vs);
        self.matrix.stamp_matrix(n1, vn, gain);
        self.matrix.stamp_matrix(n2, vn, -gain);
    }

    // control voltage source vs with voltage from n1 to n2
    pub fn stamp_vcvs(&mut self, n1: usize, n2: usize, coef: f64, vs: usize) {
        let vn = self.vs_row(vs);
        self.matrix.stamp_matrix(vn, n1, coef);
        self.matrix.stamp_matrix(vn, n2, -coef);
    }
}
