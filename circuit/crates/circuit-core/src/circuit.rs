//! Analyze pipeline: wire closure, node list, validation, stamping.
//! Port of CirSim.calculateWireClosure/setGroundNode/makeNodeList/
//! calcWireInfo/findUnconnectedNodes/validateCircuit/analyzeCircuit/stampCircuit.

use std::collections::HashMap;

use crate::elm::{ElmKind, CircuitElm};
use crate::geom::Pt;
use crate::matrix::MatrixState;
use crate::sim::{CircuitNode, CircuitNodeLink, Simulator, WireInfo};

impl Simulator {
    // Java analyzeCircuit
    pub fn analyze(&mut self) {
        if self.elms.is_empty() {
            self.post_draw_list.clear();
            self.bad_connection_list.clear();
            return;
        }
        self.cx.stop_message = None;
        self.stop_elm = None;
        self.node_list = Vec::new();
        // Java rebuilds voltageSources[] from scratch on every analyze;
        // leaving stale entries here would shift vs row indices on re-analyze
        self.voltage_sources.clear();
        // Java: LabeledNodeElm.resetNodeList() before makeNodeList()
        crate::elm::labelednode::reset_node_list();

        self.calculate_wire_closure();
        self.set_ground_node();

        // allocate nodes and voltage sources
        let post_count_map = self.make_node_list();

        self.make_post_draw_list(post_count_map);
        if !self.calc_wire_info() {
            return;
        }

        let mut vscount = 0usize;
        self.cx.circuit_non_linear = false;

        // determine if circuit is nonlinear. also set voltage sources
        let n = self.elms.len();
        for i in 0..n {
            if self.elms[i].non_linear() {
                self.cx.circuit_non_linear = true;
            }
            let ivs = self.elms[i].voltage_source_count();
            for j in 0..ivs {
                self.voltage_sources.push(i);
                self.elms[i].set_voltage_source(j, vscount);
                vscount += 1;
            }
        }

        // show resistance in voltage sources if there's only one
        self.show_resistance_in_voltage_sources = true;
        let mut got_voltage_source = false;
        for ce in self.elms.iter() {
            if ce.kind() == ElmKind::Voltage {
                if got_voltage_source {
                    self.show_resistance_in_voltage_sources = false;
                } else {
                    got_voltage_source = true;
                }
            }
        }

        self.find_unconnected_nodes();
        if !self.validate_circuit() {
            return;
        }

        self.cx.time_step = self.max_time_step;
        if let Err(e) = self.stamp_circuit() {
            self.stop(&e, None);
        }
        self.need_analyze = false;
    }

    // Java calculateWireClosure: group wire endpoints into connected sets
    fn calculate_wire_closure(&mut self) {
        self.wire_info_list = Vec::new();
        // map point -> group id; groups[i] = node number or -1
        let mut node_map: HashMap<(i32, i32), usize> = HashMap::new();
        let mut groups: Vec<i32> = Vec::new();
        let n = self.elms.len();
        for i in 0..n {
            if self.elms[i].kind() != ElmKind::Wire {
                continue;
            }
            let we = self.elms[i]
                .as_any_mut()
                .downcast_mut::<crate::elm::wire::WireElm>()
                .unwrap();
            we.has_wire_info = false;
            let p0 = we.get_post(0);
            let p1 = we.get_post(1);
            self.wire_info_list.push(WireInfo {
                wire: i,
                post: 0,
                neighbors: Vec::new(),
            });
            let cn = node_map.get(&(p0.x, p0.y)).copied();
            let cn2 = node_map.get(&(p1.x, p1.y)).copied();
            match (cn, cn2) {
                (Some(a), Some(b)) if a != b => {
                    // merge: all keys pointing to b now point to a
                    for v in node_map.values_mut() {
                        if *v == b {
                            *v = a;
                        }
                    }
                }
                (Some(a), None) => {
                    node_map.insert((p1.x, p1.y), a);
                }
                (None, Some(b)) => {
                    node_map.insert((p0.x, p0.y), b);
                }
                _ => {
                    // both present-and-equal, or both missing
                    if cn.is_none() {
                        let g = groups.len();
                        groups.push(-1);
                        node_map.insert((p0.x, p0.y), g);
                        node_map.insert((p1.x, p1.y), g);
                    }
                }
            }
        }
        // stash node_map state for set_ground_node/make_node_list via fields
        self.node_map = node_map;
        self.node_map_groups = groups;
    }

    // Java setGroundNode: find or allocate ground node
    fn set_ground_node(&mut self) {
        let mut got_ground = false;
        let mut got_rail = false;
        let mut volt: Option<usize> = None;
        for (i, ce) in self.elms.iter().enumerate() {
            let k = ce.kind();
            if k == ElmKind::Ground {
                got_ground = true;
                break;
            }
            if k == ElmKind::Raw && ce.voltage_source_count() > 0 && ce.post_count() == 1 {
                // RailElm placeholder behavior would go here in later phases
                got_rail = true;
            }
            if volt.is_none() && k == ElmKind::Voltage {
                volt = Some(i);
            }
        }
        if !got_ground {
            if let Some(vi) = volt {
                if !got_rail {
                    // voltage source's first terminal is ground
                    self.node_list.push(CircuitNode {
                        links: Vec::new(),
                        internal: false,
                    });
                    let pt = self.elms[vi].get_post(0);
                    if let Some(&g) = self.node_map.get(&(pt.x, pt.y)) {
                        self.node_map_groups[g] = 0;
                    } else {
                        let g = self.node_map_groups.len();
                        self.node_map_groups.push(0);
                        self.node_map.insert((pt.x, pt.y), g);
                    }
                    return;
                }
            }
        }
        // otherwise allocate extra node for ground
        self.node_list.push(CircuitNode {
            links: Vec::new(),
            internal: false,
        });
    }

    // Java makeNodeList. Returns post count map for makePostDrawList.
    fn make_node_list(&mut self) -> HashMap<(i32, i32), u32> {
        let mut post_count_map: HashMap<(i32, i32), u32> = HashMap::new();
        let n = self.elms.len();
        for i in 0..n {
            let inodes = self.elms[i].internal_node_count();
            let posts = self.elms[i].post_count();
            for j in 0..posts {
                let pt = self.elms[i].get_post(j);
                *post_count_map.entry((pt.x, pt.y)).or_insert(0) += 1;
                let cln = self.node_map.get(&(pt.x, pt.y)).copied();
                let unallocated = cln
                    .map(|g| self.node_map_groups[g] == -1)
                    .unwrap_or(true);
                if unallocated {
                    let node = self.node_list.len();
                    self.node_list.push(CircuitNode {
                        links: vec![CircuitNodeLink { num: j, elm: i }],
                        internal: false,
                    });
                    self.elms[i].set_node(j, node);
                    if let Some(g) = cln {
                        self.node_map_groups[g] = node as i32;
                    } else {
                        let g = self.node_map_groups.len();
                        self.node_map_groups.push(node as i32);
                        self.node_map.insert((pt.x, pt.y), g);
                    }
                } else {
                    let g = cln.unwrap();
                    let node = self.node_map_groups[g] as usize;
                    self.node_list[node]
                        .links
                        .push(CircuitNodeLink { num: j, elm: i });
                    self.elms[i].set_node(j, node);
                    // ground node voltage must stay 0
                    if node == 0 {
                        self.elms[i].set_node_voltage(j, 0.0);
                    }
                }
            }
            for j in 0..inodes {
                let node = self.node_list.len();
                self.node_list.push(CircuitNode {
                    links: vec![CircuitNodeLink {
                        num: j + posts,
                        elm: i,
                    }],
                    internal: true,
                });
                self.elms[i].set_node(j + posts, node);
            }
        }
        post_count_map
    }

    // Java makePostDrawList
    fn make_post_draw_list(&mut self, post_count_map: HashMap<(i32, i32), u32>) {
        self.post_draw_list.clear();
        self.bad_connection_list.clear();
        for ((x, y), &count) in post_count_map.iter() {
            if count != 2 {
                self.post_draw_list.push(Pt::new(*x, *y));
            }
            if count == 1 {
                let cn = Pt::new(*x, *y);
                let mut bad = false;
                for ce in self.elms.iter() {
                    if bad {
                        break;
                    }
                    if ce.is_graphic() {
                        continue;
                    }
                    if !ce.base().bounding_box.contains(cn.x, cn.y) {
                        continue;
                    }
                    let pc = ce.post_count();
                    let mut k = 0;
                    while k != pc {
                        let p = ce.get_post(k);
                        if p.x == cn.x && p.y == cn.y {
                            break;
                        }
                        k += 1;
                    }
                    if k == pc {
                        bad = true;
                    }
                }
                if bad {
                    self.bad_connection_list.push(cn);
                }
            }
        }
    }

    // Java calcWireInfo
    fn calc_wire_info(&mut self) -> bool {
        let mut moved = 0usize;
        let mut i = 0usize;
        while i < self.wire_info_list.len() {
            let wire = self.wire_info_list[i].wire;
            let node0 = self.elms[wire].base().nodes[0];
            let (wx, wy, wx2, wy2) = {
                let b = self.elms[wire].base();
                (b.x, b.y, b.x2, b.y2)
            };
            let mut neighbors0: Vec<usize> = Vec::new();
            let mut neighbors1: Vec<usize> = Vec::new();
            let mut is_ready0 = true;
            let mut is_ready1 = true;
            let links: Vec<(usize, usize)> = self.node_list[node0]
                .links
                .iter()
                .map(|l| (l.elm, l.num))
                .collect();
            for (elm_idx, num) in links {
                if elm_idx == wire {
                    continue;
                }
                let pt = self.elms[elm_idx].get_post(num);
                let not_ready = self.elms[elm_idx].kind() == ElmKind::Wire
                    && !self.elms[elm_idx]
                        .as_any_mut()
                        .downcast_mut::<crate::elm::wire::WireElm>()
                        .unwrap()
                        .has_wire_info;
                if pt.x == wx && pt.y == wy {
                    neighbors0.push(elm_idx);
                    if not_ready {
                        is_ready0 = false;
                    }
                } else if pt.x == wx2 && pt.y == wy2 {
                    neighbors1.push(elm_idx);
                    if not_ready {
                        is_ready1 = false;
                    }
                }
            }
            if is_ready0 {
                self.wire_info_list[i].neighbors = neighbors0;
                self.wire_info_list[i].post = 0;
                let wire = self.wire_info_list[i].wire;
                self.elms[wire]
                    .as_any_mut()
                    .downcast_mut::<crate::elm::wire::WireElm>()
                    .unwrap()
                    .has_wire_info = true;
                moved = 0;
                i += 1;
            } else if is_ready1 {
                self.wire_info_list[i].neighbors = neighbors1;
                self.wire_info_list[i].post = 1;
                let wire = self.wire_info_list[i].wire;
                self.elms[wire]
                    .as_any_mut()
                    .downcast_mut::<crate::elm::wire::WireElm>()
                    .unwrap()
                    .has_wire_info = true;
                moved = 0;
                i += 1;
            } else {
                // move to end and retry later
                let wi = self.wire_info_list.remove(i);
                self.wire_info_list.push(wi);
                moved += 1;
                if moved > self.wire_info_list.len() * 2 {
                    self.stop("wire loop detected", Some(wire));
                    return false;
                }
            }
        }
        true
    }

    // Java findUnconnectedNodes
    fn find_unconnected_nodes(&mut self) {
        let node_count = self.node_list.len();
        let mut closure = vec![false; node_count];
        closure[0] = true;
        self.unconnected_nodes = Vec::new();
        let mut changed = true;
        while changed {
            changed = false;
            // collect connection info without borrowing conflicts
            for i in 0..self.elms.len() {
                if self.elms[i].kind() == ElmKind::Wire {
                    continue;
                }
                let ccn = self.elms[i].connection_node_count();
                for j in 0..ccn {
                    let nj = self.elms[i].connection_node(j);
                    if !closure[nj] {
                        if self.elms[i].has_ground_connection(j) {
                            closure[nj] = true;
                            changed = true;
                        }
                        continue;
                    }
                    for k in 0..ccn {
                        if j == k {
                            continue;
                        }
                        let kn = self.elms[i].connection_node(k);
                        if self.elms[i].get_connection(j, k) && !closure[kn] {
                            closure[kn] = true;
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                continue;
            }
            // connect one unconnected node to ground via big resistor, retry
            for i in 0..node_count {
                if !closure[i] && !self.node_list[i].internal {
                    self.unconnected_nodes.push(i);
                    closure[i] = true;
                    changed = true;
                    break;
                }
            }
        }
    }

    // Java connectUnconnectedNodes
    fn connect_unconnected_nodes(&mut self) {
        let nodes = self.unconnected_nodes.clone();
        for n in nodes {
            self.cx.stamp_resistor(0, n, 1e8);
        }
    }

    // Java validateCircuit
    fn validate_circuit(&mut self) -> bool {
        let n = self.elms.len();
        for i in 0..n {
            let kind = self.elms[i].kind();
            // inductors with no current path
            if kind == ElmKind::Inductor {
                let (n0, n1) = {
                    let b = self.elms[i].base();
                    (b.nodes[0], b.nodes[1])
                };
                let mut fpi = FindPathInfo::new(FindPathInfo::INDUCT, i, n1, self.node_list.len());
                if !fpi.find_path(n0, self) {
                    self.elms[i].reset();
                }
            }
            // current sources with no current path
            if kind == ElmKind::Current {
                let (n0, n1) = {
                    let b = self.elms[i].base();
                    (b.nodes[0], b.nodes[1])
                };
                let mut fpi = FindPathInfo::new(FindPathInfo::INDUCT, i, n1, self.node_list.len());
                let broken = !fpi.find_path(n0, self);
                self.elms[i].set_broken(broken);
            }
            // voltage source or wire loops
            if self.elms[i].post_count() == 2
                && (kind == ElmKind::Voltage
                    || (self.elms[i].is_wire() && kind != ElmKind::Wire))
            {
                let (n0, n1) = {
                    let b = self.elms[i].base();
                    (b.nodes[0], b.nodes[1])
                };
                let mut fpi =
                    FindPathInfo::new(FindPathInfo::VOLTAGE, i, n1, self.node_list.len());
                if fpi.find_path(n0, self) {
                    self.stop("Voltage source/wire loop with no resistance!", Some(i));
                    return false;
                }
            }
            // capacitors: shorted or cap-voltage loop
            if kind == ElmKind::Capacitor || kind == ElmKind::PolarCapacitor {
                let (n0, n1) = {
                    let b = self.elms[i].base();
                    (b.nodes[0], b.nodes[1])
                };
                let mut fpi = FindPathInfo::new(FindPathInfo::SHORT, i, n1, self.node_list.len());
                if fpi.find_path(n0, self) {
                    self.elms[i].shorted();
                } else {
                    let mut fpi =
                        FindPathInfo::new(FindPathInfo::CAP_V, i, n1, self.node_list.len());
                    if fpi.find_path(n0, self) {
                        self.stop("Capacitor loop with no resistance!", Some(i));
                        return false;
                    }
                }
            }
        }
        true
    }

    // Java stampCircuit
    pub fn stamp_circuit(&mut self) -> Result<(), String> {
        let matrix_size = self.node_list.len() - 1 + self.voltage_sources.len();
        self.cx.matrix = MatrixState::new(matrix_size);
        self.cx.node_count = self.node_list.len();
        self.node_voltages = vec![0.0; self.node_list.len() - 1];
        if self.last_node_voltages.len() != self.node_voltages.len() {
            self.last_node_voltages = vec![0.0; self.node_voltages.len()];
        }

        self.connect_unconnected_nodes();

        // stamp linear circuit elements
        let n = self.elms.len();
        for i in 0..n {
            let elm = &mut self.elms[i];
            elm.stamp(&mut self.cx);
        }

        self.cx.matrix.simplify()?;

        // if the matrix is linear we can factor it once here
        if !self.cx.circuit_non_linear && !self.cx.matrix.lu_factor() {
            return Err("Singular matrix!".to_string());
        }
        Ok(())
    }
}

// Java FindPathInfo: search for loops subject to type constraints
pub struct FindPathInfo {
    kind: usize,
    visited: Vec<bool>,
    dest: usize,
    first_elm: usize,
}

impl FindPathInfo {
    pub const INDUCT: usize = 1;
    pub const VOLTAGE: usize = 2;
    pub const SHORT: usize = 3;
    pub const CAP_V: usize = 4;

    pub fn new(kind: usize, first_elm: usize, dest: usize, node_count: usize) -> Self {
        FindPathInfo {
            kind,
            visited: vec![false; node_count],
            dest,
            first_elm,
        }
    }

    pub fn find_path(&mut self, n1: usize, sim: &Simulator) -> bool {
        if n1 == self.dest {
            return true;
        }
        if self.visited[n1] {
            return false;
        }
        self.visited[n1] = true;
        for i in 0..sim.elms.len() {
            if i == self.first_elm {
                continue;
            }
            let ce: &dyn CircuitElm = sim.elms[i].as_ref();
            let kind = ce.kind();
            if self.kind == Self::INDUCT && kind == ElmKind::Current {
                continue;
            }
            if self.kind == Self::VOLTAGE
                && !(ce.is_wire() || kind == ElmKind::Voltage || kind == ElmKind::Ground)
            {
                continue;
            }
            if self.kind == Self::SHORT && !ce.is_wire() {
                continue;
            }
            if self.kind == Self::CAP_V
                && !(ce.is_wire()
                    || kind == ElmKind::Capacitor
                    || kind == ElmKind::PolarCapacitor
                    || kind == ElmKind::Voltage)
            {
                continue;
            }
            if n1 == 0 {
                // path can go through ground
                let ccn = ce.connection_node_count();
                let mut found = false;
                for j in 0..ccn {
                    if ce.has_ground_connection(j) {
                        let cn = ce.connection_node(j);
                        if self.find_path(cn, sim) {
                            found = true;
                            break;
                        }
                    }
                }
                if found {
                    return true;
                }
            }
            let ccn = ce.connection_node_count();
            let mut j = 0;
            while j != ccn {
                if ce.connection_node(j) == n1 {
                    break;
                }
                j += 1;
            }
            if j == ccn {
                continue;
            }
            if ce.has_ground_connection(j) && self.find_path(0, sim) {
                return true;
            }
            if self.kind == Self::INDUCT && kind == ElmKind::Inductor {
                // inductors can use paths with other inductors of matching current
                let mut c = ce.get_current();
                if j == 0 {
                    c = -c;
                }
                let first_current = sim.elms[self.first_elm].get_current();
                if (c - first_current).abs() > 1e-10 {
                    continue;
                }
            }
            for k in 0..ccn {
                if j == k {
                    continue;
                }
                if ce.get_connection(j, k) && self.find_path(ce.connection_node(k), sim) {
                    return true;
                }
            }
        }
        false
    }
}
