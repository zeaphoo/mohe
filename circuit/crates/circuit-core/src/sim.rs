//! Simulator: owns elements, node list, matrix, and the run loop.
//! Port of the stateful parts of CirSim.java.

use std::collections::HashMap;

use crate::cx::Cx;
use crate::dump::{dump_circuit, read_circuit, LoadedCircuit, Options};
use crate::elm::models::ModelRegistry;
use crate::elm::CircuitElm;
use crate::geom::Pt;

pub struct CircuitNodeLink {
    pub num: usize, // post number within the element
    pub elm: usize, // index into Simulator::elms
}

pub struct CircuitNode {
    pub links: Vec<CircuitNodeLink>,
    pub internal: bool,
}

pub struct WireInfo {
    pub wire: usize,           // element index
    pub post: usize,           // which post's neighbors determine current
    pub neighbors: Vec<usize>, // element indices sharing that post
}

pub trait StepHook {
    fn time_step(&mut self, sim: &Simulator);
}

pub struct Simulator {
    pub cx: Cx,
    pub elms: Vec<Box<dyn CircuitElm>>,
    pub models: ModelRegistry,
    pub node_list: Vec<CircuitNode>,
    pub voltage_sources: Vec<usize>, // elm index per voltage source
    pub wire_info_list: Vec<WireInfo>,
    pub unconnected_nodes: Vec<usize>,
    pub node_voltages: Vec<f64>,
    pub last_node_voltages: Vec<f64>,
    pub post_draw_list: Vec<Pt>,
    pub bad_connection_list: Vec<Pt>,

    pub max_time_step: f64,
    pub time_step_accum: f64,
    pub time_step_count: u64,
    pub steps: u64,
    pub speed_bar: i32,
    pub current_bar: i32,
    pub power_bar: i32,
    pub voltage_range: f64,
    pub show_dots: bool,
    pub show_volts: bool,
    pub show_power: bool,
    pub show_values: bool,
    pub small_grid: bool,

    pub stop_elm: Option<usize>,
    pub need_analyze: bool,
    pub sim_running: bool,
    pub last_iter_time: u64,
    pub last_frame_time: u64,
    pub show_resistance_in_voltage_sources: bool,

    pub scope_lines: Vec<String>,
    pub adjustable_lines: Vec<String>,
    pub hint: Option<(i32, i32, i32)>,

    pub step_hooks: Vec<Box<dyn StepHook>>,

    // wire-closure map: grid point -> group index; group value = node number or -1
    pub node_map: HashMap<(i32, i32), usize>,
    pub node_map_groups: Vec<i32>,
}

impl Simulator {
    pub fn new() -> Self {
        Simulator {
            cx: Cx::new(),
            elms: Vec::new(),
            models: ModelRegistry::new(),
            node_list: Vec::new(),
            voltage_sources: Vec::new(),
            wire_info_list: Vec::new(),
            unconnected_nodes: Vec::new(),
            node_voltages: Vec::new(),
            last_node_voltages: Vec::new(),
            post_draw_list: Vec::new(),
            bad_connection_list: Vec::new(),
            max_time_step: 5e-6,
            time_step_accum: 0.0,
            time_step_count: 0,
            steps: 0,
            speed_bar: 117,
            current_bar: 50,
            power_bar: 50,
            voltage_range: 5.0,
            show_dots: true, // Java dotsCheckItem.setState(true)
            show_volts: true,
            show_power: false,
            show_values: true,
            small_grid: false,
            stop_elm: None,
            need_analyze: true,
            sim_running: true,
            last_iter_time: 0,
            last_frame_time: 0,
            show_resistance_in_voltage_sources: true,
            scope_lines: Vec::new(),
            adjustable_lines: Vec::new(),
            hint: None,
            step_hooks: Vec::new(),
            node_map: HashMap::new(),
            node_map_groups: Vec::new(),
        }
    }

    pub fn grid_size(&self) -> i32 {
        if self.small_grid {
            8
        } else {
            16
        }
    }

    pub fn get_iter_count(&self) -> f64 {
        if self.speed_bar == 0 {
            return 0.0;
        }
        0.1 * ((self.speed_bar - 61) as f64 / 24.0).exp()
    }

    // Java stop(): record error, halt simulation
    pub fn stop(&mut self, msg: &str, elm: Option<usize>) {
        self.cx.stop(msg);
        self.stop_elm = elm;
        self.sim_running = false;
        self.need_analyze = false;
    }

    // load a circuit from text, replacing current contents
    pub fn load_circuit(&mut self, text: &str) -> Result<(), String> {
        let lc = read_circuit(text)?;
        self.install(lc);
        Ok(())
    }

    pub fn install(&mut self, lc: LoadedCircuit) {
        self.cx.stop_message = None;
        self.stop_elm = None;
        self.elms = lc.elms;
        self.models = lc.models;
        self.cx.t = 0.0;
        self.time_step_accum = 0.0;
        let o = &lc.options;
        self.max_time_step = o.max_time_step;
        self.cx.min_time_step = o.min_time_step;
        self.cx.adjust_time_step = o.adjust_time_step;
        self.speed_bar = o.iter_count;
        self.current_bar = o.current_bar;
        self.power_bar = o.power_bar;
        self.voltage_range = o.voltage_range;
        self.show_dots = o.dots;
        self.show_volts = o.show_volts;
        self.show_power = o.show_power;
        self.show_values = o.show_values;
        self.small_grid = o.small_grid;
        self.last_iter_time = 0;
        self.scope_lines = lc.scope_lines;
        self.adjustable_lines = lc.adjustable_lines;
        self.hint = lc.hint;
        self.need_analyze = true;
        self.sim_running = true;
        self.analyze();
    }

    pub fn options(&self) -> Options {
        Options {
            dots: self.show_dots,
            small_grid: self.small_grid,
            show_volts: self.show_volts,
            show_power: self.show_power,
            show_values: self.show_values,
            adjust_time_step: self.cx.adjust_time_step,
            max_time_step: self.max_time_step,
            min_time_step: self.cx.min_time_step,
            iter_count: self.speed_bar,
            current_bar: self.current_bar,
            power_bar: self.power_bar,
            voltage_range: self.voltage_range,
        }
    }

    pub fn dump(&mut self) -> String {
        dump_circuit(
            &self.options(),
            &mut self.elms,
            &mut self.models,
            &self.scope_lines,
            &self.adjustable_lines,
            self.hint,
        )
    }

    // Java applySolvedRightSide
    fn apply_solved_right_side(&mut self, rs: &[f64]) {
        let full = self.cx.matrix.full_size;
        let node_count = self.node_list.len();
        let mut src_voltages = vec![0.0f64; node_count - 1];
        let mut vs_currents: Vec<(usize, f64)> = Vec::new();
        for j in 0..full {
            let ri = &self.cx.matrix.row_info[j];
            let res = if ri.kind == crate::matrix::RowKind::Const {
                ri.value
            } else {
                rs[ri.map_col as usize]
            };
            if res.is_nan() {
                self.cx.converged = false;
                break;
            }
            if j < node_count - 1 {
                src_voltages[j] = res;
            } else {
                let ji = j - (node_count - 1);
                vs_currents.push((ji, res));
            }
        }
        for (ji, res) in vs_currents {
            let elm = self.voltage_sources[ji];
            self.elms[elm].set_current(ji, res);
        }
        self.set_node_voltages(&src_voltages);
        self.node_voltages = src_voltages;
    }

    // Java setNodeVoltages
    pub fn set_node_voltages(&mut self, nv: &[f64]) {
        let links: Vec<(usize, usize, f64)> = (0..nv.len())
            .flat_map(|j| {
                let cn = &self.node_list[j + 1];
                cn.links
                    .iter()
                    .map(move |l| (l.elm, l.num, nv[j]))
            })
            .collect();
        for (elm, num, v) in links {
            self.elms[elm].set_node_voltage(num, v);
        }
    }

    // Java calcWireCurrents
    pub fn calc_wire_currents(&mut self) {
        let mut wire_currents: Vec<(usize, f64)> = Vec::new();
        for wi in &self.wire_info_list {
            let mut cur = 0.0;
            let p = self.elms[wi.wire].get_post(wi.post);
            for &nb in &wi.neighbors {
                let n = self.elms[nb].get_node_at_point(p.x, p.y);
                cur += self.elms[nb].get_current_into_node(n);
            }
            wire_currents.push((wi.wire, if wi.post == 0 { cur } else { -cur }));
        }
        for (w, c) in wire_currents {
            self.elms[w].set_current(usize::MAX, c);
        }
    }

    fn notify_time_step(&mut self) {
        let mut hooks = std::mem::take(&mut self.step_hooks);
        for h in hooks.iter_mut() {
            h.time_step(self);
        }
        self.step_hooks = hooks;
    }

    // Java runCircuit. now_ms is the wall clock (Java System.currentTimeMillis).
    pub fn run_circuit(&mut self, did_analyze: bool, now_ms: u64) {
        self.run_circuit_cb(did_analyze, now_ms, &mut |_| {});
    }

    // run_circuit with a per-timestep callback (Java calls scopes[i].timeStep()
    // after each iteration).
    pub fn run_circuit_cb(
        &mut self,
        did_analyze: bool,
        now_ms: u64,
        cb: &mut dyn FnMut(&Simulator),
    ) {
        if self.elms.is_empty() || self.cx.stopped() || !self.sim_running {
            return;
        }
        let steprate = (160.0 * self.get_iter_count()) as u64;
        let tm = now_ms;
        let lit = self.last_iter_time;
        if lit == 0 {
            self.last_iter_time = tm;
            return;
        }
        // for very slow simulation speeds we may not need to run
        if 1000 >= steprate * (tm - lit) && !did_analyze {
            return;
        }
        let time_step_count_at_frame_start = self.time_step_count;
        let mut good_iterations = 100i32;
        let mut good_iteration = true;

        loop {
            if good_iterations >= 3 && self.cx.time_step < self.max_time_step && good_iteration {
                // things are going well, double the time step
                self.cx.time_step = (self.cx.time_step * 2.0).min(self.max_time_step);
                if let Err(e) = self.stamp_circuit() {
                    self.stop(&e, None);
                    return;
                }
                good_iterations = 0;
            }

            let n = self.elms.len();
            for i in 0..n {
                let elm = &mut self.elms[i];
                elm.start_iteration(&mut self.cx);
            }
            self.steps += 1;
            let subiter_count = if self.cx.adjust_time_step
                && self.cx.time_step / 2.0 > self.cx.min_time_step
            {
                100usize
            } else {
                5000usize
            };
            let mut subiter = 0usize;
            while subiter != subiter_count {
                self.cx.converged = true;
                self.cx.sub_iterations = subiter;
                // restore right side (and matrix if nonlinear)
                self.cx
                    .matrix
                    .restore(self.cx.circuit_non_linear);
                let n = self.elms.len();
                for i in 0..n {
                    let elm = &mut self.elms[i];
                    elm.do_step(&mut self.cx);
                }
                if self.cx.stopped() {
                    return;
                }
                // check for nan/inf in matrix
                let size = self.cx.matrix.size;
                let mut bad = false;
                for j in 0..size {
                    for i in 0..size {
                        let x = self.cx.matrix.a[i * size + j];
                        if x.is_nan() || x.is_infinite() {
                            bad = true;
                        }
                    }
                }
                if bad {
                    self.stop("nan/infinite matrix!", None);
                    return;
                }
                if self.cx.circuit_non_linear {
                    if self.cx.converged && subiter > 0 {
                        break;
                    }
                    if !self.cx.matrix.lu_factor() {
                        self.stop("Singular matrix!", None);
                        return;
                    }
                }
                let mut rhs = self.cx.matrix.rhs.clone();
                self.cx.matrix.lu_solve(&mut rhs);
                self.apply_solved_right_side(&rhs);
                if !self.cx.circuit_non_linear {
                    break;
                }
                subiter += 1;
            }
            if subiter == subiter_count {
                // convergence failed
                good_iterations = 0;
                if self.cx.adjust_time_step {
                    self.cx.time_step /= 2.0;
                }
                if self.cx.time_step < self.cx.min_time_step || !self.cx.adjust_time_step {
                    self.stop("Convergence failed!", None);
                    break;
                }
                // reset circuit state to the way it was at start of iteration
                let lnv = self.last_node_voltages.clone();
                self.set_node_voltages(&lnv);
                if let Err(e) = self.stamp_circuit() {
                    self.stop(&e, None);
                    return;
                }
                continue;
            }
            if subiter < 3 && good_iteration {
                good_iterations += 1;
            } else {
                good_iterations = 0;
            }
            self.cx.t += self.cx.time_step;
            self.time_step_accum += self.cx.time_step;
            good_iteration = true;
            if self.time_step_accum >= self.max_time_step {
                self.time_step_accum -= self.max_time_step;
                self.time_step_count += 1;
            }
            let n = self.elms.len();
            for i in 0..n {
                let elm = &mut self.elms[i];
                elm.step_finished(&mut self.cx);
            }
            self.calc_wire_currents();
            cb(self);
            self.notify_time_step();
            // save last node voltages so we can restart the next iteration
            self.last_node_voltages = self.node_voltages.clone();

            let tm = now_ms;
            // Check whether enough time has elapsed to perform an *additional*
            // iteration after those we have already completed.
            if (self.time_step_count - time_step_count_at_frame_start) * 1000
                >= steprate * (tm - lit)
                || tm - self.last_frame_time > 500
            {
                break;
            }
            if !self.sim_running {
                break;
            }
        }
        self.last_iter_time = now_ms;
    }
}
