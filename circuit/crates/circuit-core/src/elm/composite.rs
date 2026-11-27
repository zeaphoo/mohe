//! CompositeElm base + CustomCompositeElm (dump type 410) + CustomCompositeModel,
//! port of CompositeElm.java / CustomCompositeElm.java / CustomCompositeModel.java /
//! CustomCompositeChipElm.java. Chip geometry/drawing is inlined.

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::{EditInfo, EditKind, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{create_from_dump, dump_elm, escape, unescape, Toks};
use crate::geom::Pt;
use crate::unitfmt::get_voltage_text;

// CompositeElm.FLAG_ESCAPE: sub-element dumps use escape() instead of '_'
pub const FLAG_ESCAPE: u32 = 1;
// ChipElm sides
const SIDE_W: i32 = 2;

// Java CustomCompositeElm.lastModelName
static LAST_MODEL_NAME: Mutex<String> = Mutex::new(String::new());

fn last_model_name() -> String {
    let g = LAST_MODEL_NAME.lock().unwrap();
    if g.is_empty() {
        "default".to_string()
    } else {
        g.clone()
    }
}

#[derive(Clone, Debug)]
pub struct ExtListEntry {
    pub name: String,
    pub node: i32,
    pub pos: i32,
    pub side: i32,
}

#[derive(Clone, Debug)]
pub struct CustomCompositeModel {
    pub flags: i32,
    pub size_x: i32,
    pub size_y: i32,
    pub name: String,
    pub node_list: String,
    pub ext_list: Vec<ExtListEntry>,
    pub elm_dump: String,
    pub dumped: bool,
}

impl CustomCompositeModel {
    // Java getModelWithName("default") stub model
    pub fn default_model() -> Self {
        CustomCompositeModel {
            flags: 0,
            size_x: 1,
            size_y: 1,
            name: "default".to_string(),
            node_list: "GroundElm 1".to_string(),
            ext_list: vec![ExtListEntry {
                name: "gnd".to_string(),
                node: 1,
                pos: 0,
                side: SIDE_W,
            }],
            elm_dump: "0 0".to_string(),
            dumped: false,
        }
    }

    // Parse a '.' model line (with or without the leading ". ")
    pub fn from_line(line: &str) -> Option<Self> {
        let line = line.strip_prefix('.').unwrap_or(line);
        let mut toks = Toks::new(line);
        let name = unescape(toks.next_str()?);
        let flags = toks.next_i32()?;
        let size_x = toks.next_i32()?;
        let size_y = toks.next_i32()?;
        let ext_count = toks.next_i32()?;
        let mut ext_list = Vec::new();
        for _ in 0..ext_count {
            let s = unescape(toks.next_str()?);
            let n = toks.next_i32()?;
            let p = toks.next_i32()?;
            let sd = toks.next_i32()?;
            ext_list.push(ExtListEntry {
                name: s,
                node: n,
                pos: p,
                side: sd,
            });
        }
        let node_list = unescape(toks.next_str()?);
        let elm_dump = unescape(toks.next_str()?);
        Some(CustomCompositeModel {
            flags,
            size_x,
            size_y,
            name,
            node_list,
            ext_list,
            elm_dump,
            dumped: false,
        })
    }

    // Java dump() content (keeps the leading ". ")
    pub fn to_line(&self) -> String {
        let mut str = format!("{} 0 {} {} {} ", escape(&self.name), self.size_x, self.size_y, self.ext_list.len()); // Java always dumps flags as 0
        for (i, ent) in self.ext_list.iter().enumerate() {
            if i > 0 {
                str.push(' ');
            }
            str.push_str(&format!(
                "{} {} {} {}",
                escape(&ent.name),
                ent.node,
                ent.pos,
                ent.side
            ));
        }
        str.push(' ');
        str.push_str(&escape(&self.node_list));
        str.push(' ');
        str.push_str(&escape(&self.elm_dump));
        format!(". {}", str)
    }

    pub fn dump(&mut self) -> String {
        self.dumped = true;
        self.to_line()
    }
}

// ---- subcircuit state, port of CompositeElm's loadComposite machinery ----

#[derive(Clone, Debug)]
pub struct CompLink {
    pub elm: usize,
    pub num: usize,
}

#[derive(Clone, Debug)]
pub struct CompNode {
    pub links: Vec<CompLink>,
}

struct VsRecord {
    elm: usize,
    vs_num_for_element: usize,
    vs_node: usize,
}

pub struct CompositeState {
    pub elms: Vec<Box<dyn CircuitElm>>,
    pub node_list: Vec<CompNode>,
    pub num_posts: usize,
    pub num_nodes: usize,
    vs: Vec<VsRecord>,
}

// class name -> dump type for sub-elements (port of CirSim.constructElement subset)
fn name_to_type(name: &str) -> Option<u32> {
    match name {
        "GroundElm" => Some(b'g' as u32),
        "ResistorElm" => Some(b'r' as u32),
        "WireElm" => Some(b'w' as u32),
        "CapacitorElm" => Some(b'c' as u32),
        "PolarCapacitorElm" => Some(209),
        "InductorElm" => Some(b'l' as u32),
        "SwitchElm" => Some(b's' as u32),
        "Switch2Elm" => Some(b'S' as u32),
        "VoltageElm" | "DCVoltageElm" => Some(b'v' as u32),
        "RailElm" => Some(b'R' as u32),
        "CurrentElm" => Some(b'i' as u32),
        "DiodeElm" => Some(b'd' as u32),
        "LEDElm" => Some(162),
        "ZenerElm" => Some(b'z' as u32),
        "TransistorElm" | "NTransistorElm" | "PTransistorElm" => Some(b't' as u32),
        "MosfetElm" => Some(b'f' as u32),
        "OpAmpElm" => Some(b'a' as u32),
        "OutputElm" => Some(b'O' as u32),
        "ProbeElm" => Some(b'p' as u32),
        "AnalogSwitchElm" => Some(159),
        "AndGateElm" => Some(150),
        "NandGateElm" => Some(151),
        "OrGateElm" => Some(152),
        "NorGateElm" => Some(153),
        "XorGateElm" => Some(154),
        _ => None,
    }
}

// default-constructed sub-element by class name (port of CirSim.constructElement)
fn default_element(
    name: &str,
    models: &mut crate::elm::models::ModelRegistry,
) -> Option<Box<dyn CircuitElm>> {
    use super::analogswitch::AnalogSwitchElm;
    use super::capacitor::CapacitorElm;
    use super::current::CurrentElm;
    use super::ground::GroundElm;
    use super::inductor::InductorElm;
    use super::opamp::OpAmpElm;
    use super::rail::RailElm;
    use super::resistor::ResistorElm;
    use super::switch_elm::{Switch2Elm, SwitchElm};
    use super::transistor::TransistorElm;
    use super::voltage::VoltageElm;
    use super::wire::WireElm;
    Some(match name {
        "GroundElm" => Box::new(GroundElm::new(0, 0, 0)),
        "ResistorElm" => Box::new(ResistorElm::new(0, 0)),
        "RailElm" => Box::new(RailElm::new(0, 0)),
        "SwitchElm" => Box::new(SwitchElm::new(0, 0)),
        "Switch2Elm" => Box::new(Switch2Elm::new(0, 0)),
        "TransistorElm" | "NTransistorElm" => {
            Box::new(TransistorElm::new(0, 0, false, models))
        }
        "PTransistorElm" => Box::new(TransistorElm::new(0, 0, true, models)),
        "WireElm" => Box::new(WireElm::new(0, 0)),
        "CapacitorElm" => Box::new(CapacitorElm::new(0, 0)),
        "InductorElm" => Box::new(InductorElm::new(0, 0)),
        "DCVoltageElm" | "VoltageElm" => Box::new(VoltageElm::new(0, 0, 0)),
        "CurrentElm" => Box::new(CurrentElm::new(0, 0)),
        "OpAmpElm" => Box::new(OpAmpElm::new(0, 0, false)),
        "AnalogSwitchElm" => Box::new(AnalogSwitchElm::new(0, 0)),
        _ => return None,
    })
}

impl CompositeState {
    // port of CompositeElm.loadComposite; st_in None = default sub-elements
    pub fn load_composite(
        st_in: Option<&mut Toks>,
        model: &str,
        external_nodes: &[i32],
        use_escape: bool,
    ) -> Result<CompositeState, String> {
        let mut elms: Vec<Box<dyn CircuitElm>> = Vec::new();
        let mut node_hash: BTreeMap<i32, CompNode> = BTreeMap::new();
        let mut models = crate::elm::models::ModelRegistry::new();
        let mut st_in = st_in;

        for line in model.split('\r') {
            let mut mt = Toks::new(line);
            let ce_type = match mt.next_str() {
                Some(t) => t,
                None => continue,
            };
            let newce = match st_in.as_deref_mut() {
                None => default_element(ce_type, &mut models)
                    .ok_or_else(|| format!("unknown subcircuit element type {}", ce_type))?,
                Some(st) => {
                    let tint = name_to_type(ce_type)
                        .ok_or_else(|| format!("unknown subcircuit element type {}", ce_type))?;
                    // read this element's dumped state token
                    let dumped = st
                        .next_str()
                        .ok_or_else(|| "missing sub-element dump".to_string())?;
                    let dumped = if use_escape {
                        unescape(dumped)
                    } else {
                        dumped.to_string()
                    };
                    let mut stce = Toks::new(&dumped);
                    let flags = stce.next_i32().unwrap_or(0) as u32;
                    create_from_dump(tint, 0, 0, 0, 0, flags, &mut stce, &mut models, &[], &[])
                        .ok_or_else(|| format!("can't create {}", ce_type))?
                }
            };
            let idx = elms.len();
            elms.push(newce);

            let mut this_post = 0usize;
            while let Some(node_of_this_post) = mt.next_i32() {
                if node_of_this_post == 0 {
                    // node 0 means ground
                    elms[idx].set_node(this_post, 0);
                    elms[idx].set_node_voltage(this_post, 0.0);
                } else {
                    let link = CompLink {
                        elm: idx,
                        num: this_post,
                    };
                    node_hash
                        .entry(node_of_this_post)
                        .or_insert_with(|| CompNode { links: Vec::new() })
                        .links
                        .push(link);
                }
                this_post += 1;
            }
        }

        // flatten: external nodes first, then the rest (Java HashMap order
        // approximated with ascending key order)
        let mut node_list: Vec<CompNode> = Vec::new();
        for &ext in external_nodes {
            match node_hash.remove(&ext) {
                Some(cn) => node_list.push(cn),
                None => return Err(format!("external node {} not found", ext)),
            }
        }
        for (_, cn) in node_hash {
            node_list.push(cn);
        }

        // allocate more nodes for sub-elements' internal nodes
        for i in 0..elms.len() {
            let inodes = elms[i].internal_node_count();
            let pc = elms[i].post_count();
            for j in 0..inodes {
                node_list.push(CompNode {
                    links: vec![CompLink {
                        elm: i,
                        num: j + pc,
                    }],
                });
            }
        }

        let num_posts = external_nodes.len();
        let num_nodes = node_list.len();

        // enumerate voltage sources
        let mut vs: Vec<VsRecord> = Vec::new();
        for i in 0..elms.len() {
            let cnt = elms[i].voltage_source_count();
            for j in 0..cnt {
                vs.push(VsRecord {
                    elm: i,
                    vs_num_for_element: j,
                    vs_node: 0,
                });
            }
        }

        Ok(CompositeState {
            elms,
            node_list,
            num_posts,
            num_nodes,
            vs,
        })
    }

    // port of CompositeElm.setNode: propagate global node number to links
    pub fn set_node(&mut self, p: usize, n: usize) {
        if p >= self.node_list.len() {
            return;
        }
        let links: Vec<(usize, usize)> = self.node_list[p]
            .links
            .iter()
            .map(|l| (l.elm, l.num))
            .collect();
        for (elm, num) in links {
            self.elms[elm].set_node(num, n);
        }
    }

    pub fn set_node_voltage(&mut self, n: usize, c: f64) {
        if n >= self.node_list.len() {
            return;
        }
        let links: Vec<(usize, usize)> = self.node_list[n]
            .links
            .iter()
            .map(|l| (l.elm, l.num))
            .collect();
        for (elm, num) in links {
            self.elms[elm].set_node_voltage(num, c);
        }
    }

    // sub-circuit simulation hooks (Java CompositeElm stamp/doStep/...)
    pub fn stamp(&mut self, cx: &mut Cx) {
        for ce in self.elms.iter_mut() {
            ce.stamp(cx);
        }
    }
    pub fn start_iteration(&mut self, cx: &mut Cx) {
        for ce in self.elms.iter_mut() {
            ce.start_iteration(cx);
        }
    }
    pub fn do_step(&mut self, cx: &mut Cx) {
        for ce in self.elms.iter_mut() {
            ce.do_step(cx);
        }
    }
    pub fn step_finished(&mut self, cx: &mut Cx) {
        for ce in self.elms.iter_mut() {
            ce.step_finished(cx);
        }
    }
    pub fn reset(&mut self) {
        for ce in self.elms.iter_mut() {
            ce.reset();
        }
    }
    pub fn get_power(&self) -> f64 {
        self.elms.iter().map(|ce| ce.get_power()).sum()
    }

    pub fn voltage_source_count(&self) -> usize {
        self.vs.len()
    }

    // port of CompositeElm.setVoltageSource
    pub fn set_voltage_source(&mut self, n: usize, v: usize) {
        if n >= self.vs.len() {
            return;
        }
        let elm = self.vs[n].elm;
        let j = self.vs[n].vs_num_for_element;
        self.elms[elm].set_voltage_source(j, v);
        self.vs[n].vs_node = v;
    }

    pub fn set_current(&mut self, vsn: usize, c: f64) {
        for vsr in &self.vs {
            if vsr.vs_node == vsn {
                let elm = vsr.elm;
                self.elms[elm].set_current(vsn, c);
            }
        }
    }

    pub fn get_current_into_node(&self, n: usize) -> f64 {
        if n >= self.node_list.len() {
            return 0.0;
        }
        let mut c = 0.0;
        for link in &self.node_list[n].links {
            c += self.elms[link.elm].get_current_into_node(link.num);
        }
        c
    }

    // port of CompositeElm.getConnection
    pub fn get_connection(&self, n1: usize, n2: usize, nodes: &[usize]) -> bool {
        let mut connected: Vec<usize> = vec![n1];
        let mut i = 0;
        while i < connected.len() {
            let n = connected[i];
            if n == n2 {
                return true;
            }
            if n < self.node_list.len() {
                for link in &self.node_list[n].links {
                    let lelm = &self.elms[link.elm];
                    for k in 0..lelm.connection_node_count() {
                        if k != link.num && lelm.get_connection(link.num, k) {
                            let kn = lelm.connection_node(k);
                            if kn == 0 {
                                return true;
                            }
                            for (m, &nm) in nodes.iter().enumerate() {
                                if nm == kn && !connected.contains(&m) {
                                    connected.push(m);
                                }
                            }
                        }
                    }
                }
            }
            i += 1;
        }
        false
    }

    // port of CompositeElm.hasGroundConnection
    pub fn has_ground_connection(&self, n1: usize, nodes: &[usize]) -> bool {
        let mut connected: Vec<usize> = vec![n1];
        let mut i = 0;
        while i < connected.len() {
            let n = connected[i];
            if n < self.node_list.len() {
                for link in &self.node_list[n].links {
                    let lelm = &self.elms[link.elm];
                    if lelm.has_ground_connection(link.num) {
                        return true;
                    }
                    for k in 0..lelm.connection_node_count() {
                        if k != link.num && lelm.get_connection(link.num, k) {
                            let kn = lelm.connection_node(k);
                            for (m, &nm) in nodes.iter().enumerate() {
                                if nm == kn && !connected.contains(&m) {
                                    connected.push(m);
                                }
                            }
                        }
                    }
                }
            }
            i += 1;
        }
        false
    }
}

// strip "TYPE 0 0 0 0 " prefix from a sub-element dump (Java replaceFirst)
pub fn strip_dump_prefix(t: &str) -> String {
    if let Some(i) = t.find(' ') {
        let rest = &t[i + 1..];
        if let Some(r) = rest.strip_prefix("0 0 0 0 ") {
            return r.to_string();
        }
    }
    t.to_string()
}

// ---- chip pin for drawing (port of CustomCompositeChipElm/ChipElm.Pin subset) ----

#[derive(Clone, Debug)]
struct CompPin {
    pos: i32,
    side: i32,
    text: String,
    line_over: bool,
    post: Pt,
    stub: Pt,
    textloc: Pt,
}

impl CompPin {
    fn new(pos: i32, side: i32, name: &str) -> Self {
        let mut p = CompPin {
            pos,
            side,
            text: name.to_string(),
            line_over: false,
            post: Pt::new(0, 0),
            stub: Pt::new(0, 0),
            textloc: Pt::new(0, 0),
        };
        // Pin.fixName
        if let Some(stripped) = p.text.strip_prefix('/') {
            p.text = stripped.to_string();
            p.line_over = true;
        }
        if p.text.eq_ignore_ascii_case("clk") {
            p.text = String::new();
        }
        p
    }

    fn set_point(
        &mut self,
        px: i32,
        py: i32,
        dx: i32,
        dy: i32,
        dax: i32,
        day: i32,
        sx: i32,
        sy: i32,
        cspc: i32,
        cspc2: i32,
    ) {
        let xa = px + cspc2 * dx * self.pos + sx;
        let ya = py + cspc2 * dy * self.pos + sy;
        self.post = Pt::new(xa + dax * cspc2, ya + day * cspc2);
        self.stub = Pt::new(xa + dax * cspc, ya + day * cspc);
        self.textloc = Pt::new(xa, ya);
    }
}

pub struct CustomCompositeElm {
    pub b: ElmBase,
    pub model_name: String,
    pub model: Option<CustomCompositeModel>,
    pub comp: Option<CompositeState>,
    posts: Vec<Pt>,
    post_count: usize,
    cspc: i32,
    cspc2: i32,
    rect: Vec<Pt>,
    pins: Vec<CompPin>,
}

impl CustomCompositeElm {
    pub fn new(x: i32, y: i32) -> Self {
        // Java: use "default" at (0,0) to avoid recursion in nested subcircuits
        let model_name = if x == 0 && y == 0 {
            "default".to_string()
        } else {
            last_model_name()
        };
        let mut e = Self::blank(x, y, x, y, FLAG_ESCAPE);
        e.model_name = model_name;
        // Java updateModels(null) tokenizes model.elmDump for default state
        let dump_tokens = if e.model_name == "default" {
            CustomCompositeModel::default_model().elm_dump
        } else {
            String::new()
        };
        let mut toks = Toks::new(&dump_tokens);
        e.update_models(&mut toks, &[]);
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut Toks,
        models: &[CustomCompositeModel],
    ) -> Self {
        let mut e = Self::blank(x, y, x2, y2, f);
        e.model_name = unescape(toks.next_str().unwrap_or("default"));
        e.update_models(toks, models);
        e
    }

    fn blank(x: i32, y: i32, x2: i32, y2: i32, f: u32) -> Self {
        let mut b = ElmBase::from_dump(x, y, x2, y2, f, 0);
        b.no_diagonal = true;
        CustomCompositeElm {
            b,
            model_name: "default".to_string(),
            model: None,
            comp: None,
            posts: Vec::new(),
            post_count: 0,
            cspc: 16, // CustomCompositeChipElm setSize(2)
            cspc2: 32,
            rect: Vec::new(),
            pins: Vec::new(),
        }
    }

    // resolve model from registry slice and build the subcircuit
    pub fn update_models(&mut self, st: &mut Toks, models: &[CustomCompositeModel]) {
        self.model = models
            .iter()
            .find(|m| m.name == self.model_name)
            .cloned()
            .or_else(|| {
                if self.model_name == "default" {
                    Some(CustomCompositeModel::default_model())
                } else {
                    None
                }
            });
        let model = match self.model.clone() {
            Some(m) => m,
            None => return, // Java: model == null -> return
        };
        self.post_count = model.ext_list.len();
        let external_nodes: Vec<i32> = model.ext_list.iter().map(|e| e.node).collect();
        let use_escape = self.b.flags & FLAG_ESCAPE != 0;
        match CompositeState::load_composite(Some(st), &model.node_list, &external_nodes, use_escape) {
            Ok(comp) => {
                self.comp = Some(comp);
            }
            Err(_) => {
                self.comp = None;
            }
        }
        self.b.flags |= FLAG_ESCAPE; // Java: new circuits dumped with escape()
        let n_nodes = self
            .comp
            .as_ref()
            .map(|c| c.num_nodes)
            .unwrap_or(self.post_count);
        self.b.alloc_nodes(n_nodes);
        self.set_points();
    }
}

impl CircuitElm for CustomCompositeElm {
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
        ElmKind::CustomComposite
    }
    fn dump_type(&self) -> u32 {
        410
    }
    // Java dump(): model name followed by escaped sub-element dumps
    fn dump_extra(&self) -> String {
        let mut s = escape(&self.model_name);
        if let Some(comp) = &self.comp {
            for ce in &comp.elms {
                let t = dump_elm(ce.as_ref());
                s.push(' ');
                s.push_str(&escape(&strip_dump_prefix(&t)));
            }
        }
        s
    }
    fn dump_model(&mut self, _models: &mut crate::elm::models::ModelRegistry) -> Option<String> {
        // child model dumping is orchestrator-level; dump our own model once
        if let Some(m) = self.model.as_mut() {
            if !m.dumped {
                return Some(m.dump());
            }
        }
        None
    }
    fn clear_dumped_flags(&mut self) {
        if let Some(m) = self.model.as_mut() {
            m.dumped = false;
        }
    }

    fn non_linear(&self) -> bool {
        true // Java: assume useful composite elements are non-linear
    }
    fn post_count(&self) -> usize {
        self.post_count
    }
    fn internal_node_count(&self) -> usize {
        match &self.comp {
            Some(c) => c.num_nodes - c.num_posts,
            None => 0,
        }
    }
    fn voltage_source_count(&self) -> usize {
        self.comp.as_ref().map(|c| c.voltage_source_count()).unwrap_or(0)
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        if let Some(c) = self.comp.as_mut() {
            c.set_voltage_source(n, v);
        }
    }
    fn set_node(&mut self, p: usize, n: usize) {
        if p < self.b.nodes.len() {
            self.b.nodes[p] = n;
        }
        if let Some(c) = self.comp.as_mut() {
            c.set_node(p, n);
        }
    }
    fn set_node_voltage(&mut self, n: usize, v: f64) {
        if n < self.b.volts.len() {
            self.b.volts[n] = v;
        }
        if let Some(c) = self.comp.as_mut() {
            c.set_node_voltage(n, v);
        }
    }
    fn get_connection(&self, n1: usize, n2: usize) -> bool {
        match &self.comp {
            Some(c) => c.get_connection(n1, n2, &self.b.nodes),
            None => false,
        }
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        match &self.comp {
            Some(c) => c.has_ground_connection(n1, &self.b.nodes),
            None => false,
        }
    }
    fn set_current(&mut self, vsn: usize, c: f64) {
        if let Some(comp) = self.comp.as_mut() {
            comp.set_current(vsn, c);
        }
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.comp.as_ref().map(|c| c.get_current_into_node(n)).unwrap_or(0.0)
    }
    fn get_power(&self) -> f64 {
        self.comp.as_ref().map(|c| c.get_power()).unwrap_or(0.0)
    }
    fn can_view_in_scope(&self) -> bool {
        false
    }

    fn reset(&mut self) {
        if let Some(c) = self.comp.as_mut() {
            c.reset();
        }
        for v in self.b.volts.iter_mut() {
            *v = 0.0;
        }
        self.b.cur_count = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        // sub-element simulation hook: stamps flow through to the global matrix
        if let Some(c) = self.comp.as_mut() {
            c.stamp(cx);
        }
    }
    fn start_iteration(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.start_iteration(cx);
        }
    }
    fn do_step(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.do_step(cx);
        }
    }
    fn step_finished(&mut self, cx: &mut Cx) {
        if let Some(c) = self.comp.as_mut() {
            c.step_finished(cx);
        }
    }

    // port of CustomCompositeElm.setPoints (chip geometry from model extList)
    fn set_points(&mut self) {
        self.b.set_points_inner();
        let (size_x, size_y) = match &self.model {
            Some(m) => (m.size_x.max(1), m.size_y.max(1)),
            None => (1, 1),
        };
        let cspc = self.cspc;
        let cspc2 = self.cspc2;
        let x0 = self.b.x + cspc2;
        let y0 = self.b.y;
        let xr = x0 - cspc;
        let yr = y0 - cspc;
        let xs = size_x * cspc2;
        let ys = size_y * cspc2;
        self.rect = vec![
            Pt::new(xr, yr),
            Pt::new(xr + xs, yr),
            Pt::new(xr + xs, yr + ys),
            Pt::new(xr, yr + ys),
        ];
        self.b.set_bbox(xr, yr, xr + xs, yr + ys);
        self.pins = Vec::new();
        if let Some(m) = self.model.clone() {
            for ent in &m.ext_list {
                let mut p = CompPin::new(ent.pos, ent.side, &ent.name);
                match p.side {
                    0 => p.set_point(x0, y0, 1, 0, 0, -1, 0, 0, cspc, cspc2),
                    1 => p.set_point(x0, y0, 1, 0, 0, 1, 0, ys - cspc2, cspc, cspc2),
                    2 => p.set_point(x0, y0, 0, 1, -1, 0, 0, 0, cspc, cspc2),
                    3 => p.set_point(x0, y0, 0, 1, 1, 0, xs - cspc2, 0, cspc, cspc2),
                    _ => {}
                }
                self.pins.push(p);
            }
        }
        self.posts = self.pins.iter().map(|p| p.post).collect();
    }

    fn get_post(&self, n: usize) -> Pt {
        self.posts.get(n).copied().unwrap_or(Pt::new(0, 0))
    }

    // port of CustomCompositeElm.draw -> chip.draw
    fn draw(&mut self, g: &mut DrawCtx) {
        let n = self.post_count.min(self.pins.len());
        let mut currents = vec![0.0f64; n];
        for i in 0..n {
            currents[i] = self.get_current_into_node(i);
        }
        for i in 0..n {
            let (post, stub) = (self.pins[i].post, self.pins[i].stub);
            self.set_voltage_color(g, self.b.volts.get(i).copied().unwrap_or(0.0));
            super::draw_thick_line(g, post, stub);
            if self.b.cur_count != 0.0 || g.sim_running {
                let cc = self.update_dot_count_cur(g, currents[i], 0.0);
                self.draw_dots(g, stub, post, cc);
            }
            g.g.set_color(g.white_color());
            let text = self.pins[i].text.clone();
            let line_over = self.pins[i].line_over;
            let max_w = 10.0 * 2.0; // 10*csize with csize=2
            let mut fsz = max_w;
            let mut sw = g.g.text_width(&text, fsz);
            while sw > max_w && fsz > 4.0 {
                fsz -= 2.0;
                sw = g.g.text_width(&text, fsz);
            }
            let tl = self.pins[i].textloc;
            g.g.text(&text, (tl.x as f64) - sw / 2.0, tl.y as f64 + fsz / 2.0, fsz);
            if line_over {
                let ya = tl.y as f64 - fsz / 2.0;
                g.g.line(
                    tl.x - (sw / 2.0) as i32,
                    ya as i32,
                    tl.x + (sw / 2.0) as i32,
                    ya as i32,
                );
            }
        }
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        let rect = self.rect.clone();
        super::draw_thick_polygon(g, &rect);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(format!(
            "subcircuit ({})",
            self.model.as_ref().map(|m| m.name.clone()).unwrap_or_default()
        ));
        if let Some(m) = &self.model {
            for i in 0..self.post_count {
                if i >= m.ext_list.len() {
                    break;
                }
                arr.push(format!(
                    "{} = {}",
                    m.ext_list[i].name,
                    get_voltage_text(self.b.volts.get(i).copied().unwrap_or(0.0))
                ));
            }
        }
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            // Java shows a Choice of all models; registry wiring is orchestrator-level
            0 => Some(EditInfo::text("Model Name", self.model_name.clone())),
            1 => Some(EditInfo {
                name: "Edit Model".to_string(),
                kind: EditKind::Button,
                no_sliders: false,
                new_dialog: false,
            }),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Text(t) = v {
                *LAST_MODEL_NAME.lock().unwrap() = t.clone();
                self.model_name = t.clone();
                // model resolution needs the registry; rebuild dump tokens from
                // the current model's defaults if it matches
                let dump_tokens = self
                    .model
                    .as_ref()
                    .map(|m| m.elm_dump.clone())
                    .unwrap_or_default();
                let mut toks = Toks::new(&dump_tokens);
                self.update_models(&mut toks, &[]);
                self.set_points();
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_line_round_trip() {
        let m = CustomCompositeModel::default_model();
        let line = m.to_line();
        let m2 = CustomCompositeModel::from_line(&line).unwrap();
        assert_eq!(m2.name, "default");
        assert_eq!(m2.node_list, "GroundElm 1");
        assert_eq!(m2.ext_list.len(), 1);
        assert_eq!(m2.ext_list[0].node, 1);
        assert_eq!(m2.elm_dump, "0 0");
        assert_eq!(m2.to_line(), line);
    }

    #[test]
    fn load_default_subcircuit() {
        let m = CustomCompositeModel::default_model();
        let mut toks = Toks::new(&m.elm_dump);
        let comp = CompositeState::load_composite(Some(&mut toks), &m.node_list, &[1], false).unwrap();
        assert_eq!(comp.num_posts, 1);
        assert_eq!(comp.elms.len(), 1);
    }
}
