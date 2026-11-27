//! CircuitElm trait and shared base, port of CircuitElm.java.

use std::any::Any;

use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{interp_point, sign, Grid, Pt, Rect};
use crate::unitfmt::{get_current_d_text, get_voltage_d_text};
pub use crate::unitfmt::{
    format as fmt_num, get_short_unit_text, get_unit_text, get_voltage_text,
};

pub mod base;
pub mod capacitor;
pub mod current;
pub mod diode;
pub mod gate;
pub mod ground;
pub mod inductor;
pub mod models;
pub mod mosfet;
pub mod opamp;
pub mod output;
pub mod probe;
pub mod raw;
pub mod resistor;
pub mod switch_elm;
pub mod transistor;
pub mod voltage;
pub mod wire;
// P2–P4 modules (being ported)
pub mod adc;
pub mod adder;
pub mod am;
pub mod ammeter;
pub mod analogswitch;
pub mod antenna;
pub mod audio;
pub mod box_elm;
pub mod cc2;
pub mod chip;
pub mod comparator;
pub mod composite;
pub mod controlled;
pub mod counter;
pub mod crystal;
pub mod customlogic;
pub mod dac;
pub mod darlington;
pub mod datarecorder;
pub mod dcmotor;
pub mod diac;
pub mod dflipflop;
pub mod expr;
pub mod fm;
pub mod fuse;
pub mod graphic;
pub mod inverter;
pub mod jfet;
pub mod jkflipflop;
pub mod labelednode;
pub mod lamp;
pub mod latch;
pub mod ldr;
pub mod ledarray;
pub mod logicinput;
pub mod logicoutput;
pub mod mbbswitch;
pub mod memristor;
pub mod monostable;
pub mod mux;
pub mod noise;
pub mod ohmmeter;
pub mod opampreal;
pub mod optocoupler;
pub mod ota;
pub mod phasecomp;
pub mod pot;
pub mod rail;
pub mod relay;
pub mod ringcounter;
pub mod schmitt;
pub mod scope_elm;
pub mod scr;
pub mod seqgen;
pub mod sevenseg;
pub mod sevensegdecoder;
pub mod shift;
pub mod sparkgap;
pub mod sram;
pub mod stoptrigger;
pub mod sweep;
pub mod testpoint;
pub mod text_elm;
pub mod tflipflop;
pub mod thermistor;
pub mod timer;
pub mod transline;
pub mod transformer;
pub mod triac;
pub mod triode;
pub mod tristrate;
pub mod tunnel_diode;
pub mod varactor;
pub mod varrail;
pub mod vco;

// scope value selectors (Java Scope.VAL_*)
pub const VAL_VOLTAGE: usize = 0;
pub const VAL_CURRENT: usize = 3;
pub const VAL_POWER: usize = 7;
pub const UNITS_V: usize = 0;
pub const UNITS_A: usize = 1;
pub const UNITS_W: usize = 2;
pub const UNITS_OHMS: usize = 3;

pub const FLAG_BACK_EULER: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ElmKind {
    Wire,
    Ground,
    Resistor,
    Capacitor,
    PolarCapacitor,
    Inductor,
    Switch,
    Switch2,
    PushSwitch,
    Voltage,
    Current,
    Clock,
    Diode,
    Led,
    Zener,
    NTransistor,
    PTransistor,
    NMosfet,
    PMosfet,
    OpAmp,
    AndGate,
    OrGate,
    NandGate,
    NorGate,
    XorGate,
    Probe,
    Output,
    // ---- P2 ----
    Rail,
    VarRail,
    Sweep,
    Noise,
    Antenna,
    Ammeter,
    OhmMeter,
    TestPoint,
    StopTrigger,
    DataRecorder,
    Fuse,
    Lamp,
    Pot,
    SparkGap,
    Memristor,
    Thermistor,
    Ldr,
    Crystal,
    TransLine,
    MbbSwitch,
    AnalogSwitch,
    AnalogSwitch2,
    NJfet,
    PJfet,
    Scr,
    Triac,
    Diac,
    TunnelDiode,
    Varactor,
    NDarlington,
    PDarlington,
    Triode,
    Transformer,
    TappedTransformer,
    CustomTransformer,
    Relay,
    TimeDelayRelay,
    DcMotor,
    Optocoupler,
    LedArray,
    OpAmpReal,
    Comparator,
    Ota,
    Cc2,
    Vcvs,
    Vccs,
    Ccvs,
    Cccs,
    Schmitt,
    InvertingSchmitt,
    Monostable,
    Vco,
    PhaseComp,
    Timer,
    Am,
    Fm,
    // ---- P3 ----
    Inverter,
    LogicInput,
    LogicOutput,
    LabeledNode,
    Text,
    Box,
    Scope,
    DFlipFlop,
    JKFlipFlop,
    TFlipFlop,
    Latch,
    Counter,
    RingCounter,
    SevenSeg,
    SevenSegDecoder,
    Multiplexer,
    DeMultiplexer,
    PisoShift,
    SipoShift,
    SeqGen,
    HalfAdder,
    FullAdder,
    TriState,
    Sram,
    Adc,
    Dac,
    // ---- P4 ----
    CustomLogic,
    CustomComposite,
    AudioInput,
    AudioOutput,
    Raw,
}

#[derive(Clone, Debug)]
pub enum EditKind {
    Value(f64),
    Text(String),
    Checkbox(bool),
    Choice { options: Vec<String>, selected: usize },
    Button,
    Info(String),
}

#[derive(Clone, Debug)]
pub struct EditInfo {
    pub name: String,
    pub kind: EditKind,
    pub no_sliders: bool,
    pub new_dialog: bool,
}

impl EditInfo {
    pub fn value(name: &str, v: f64) -> Self {
        EditInfo {
            name: name.to_string(),
            kind: EditKind::Value(v),
            no_sliders: false,
            new_dialog: false,
        }
    }
    pub fn checkbox(name: &str, b: bool) -> Self {
        EditInfo {
            name: name.to_string(),
            kind: EditKind::Checkbox(b),
            no_sliders: false,
            new_dialog: false,
        }
    }
    pub fn choice(name: &str, options: Vec<String>, selected: usize) -> Self {
        EditInfo {
            name: name.to_string(),
            kind: EditKind::Choice { options, selected },
            no_sliders: false,
            new_dialog: false,
        }
    }
    pub fn text(name: &str, s: String) -> Self {
        EditInfo {
            name: name.to_string(),
            kind: EditKind::Text(s),
            no_sliders: false,
            new_dialog: false,
        }
    }
    pub fn info(s: String) -> Self {
        EditInfo {
            name: String::new(),
            kind: EditKind::Info(s),
            no_sliders: false,
            new_dialog: false,
        }
    }
}

#[derive(Clone, Debug)]
pub enum EditValue {
    Num(f64),
    Text(String),
    Bool(bool),
    Choice(usize),
    Button,
}

// Common fields shared by all elements (Java CircuitElm fields)
#[derive(Clone)]
pub struct ElmBase {
    pub x: i32,
    pub y: i32,
    pub x2: i32,
    pub y2: i32,
    pub flags: u32,
    pub nodes: Vec<usize>,
    pub volts: Vec<f64>,
    pub volt_source: usize,
    pub dx: i32,
    pub dy: i32,
    pub dsign: i32,
    pub dn: f64,
    pub dpx1: f64,
    pub dpy1: f64,
    pub point1: Pt,
    pub point2: Pt,
    pub lead1: Pt,
    pub lead2: Pt,
    pub current: f64,
    pub cur_count: f64,
    pub bounding_box: Rect,
    pub no_diagonal: bool,
    pub selected: bool,
    pub mouse_elm: bool,
}

impl ElmBase {
    fn init(x: i32, y: i32, x2: i32, y2: i32, flags: u32, n_nodes: usize) -> Self {
        let mut b = ElmBase {
            x,
            y,
            x2,
            y2,
            flags,
            nodes: vec![0; n_nodes],
            volts: vec![0.0; n_nodes],
            volt_source: 0,
            dx: 0,
            dy: 0,
            dsign: 0,
            dn: 0.0,
            dpx1: 0.0,
            dpy1: 0.0,
            point1: Pt::new(x, y),
            point2: Pt::new(x2, y2),
            lead1: Pt::new(x, y),
            lead2: Pt::new(x2, y2),
            current: 0.0,
            cur_count: 0.0,
            bounding_box: Rect::new(
                x.min(x2),
                y.min(y2),
                (x2 - x).abs() + 1,
                (y2 - y).abs() + 1,
            ),
            no_diagonal: false,
            selected: false,
            mouse_elm: false,
        };
        b.set_points_inner();
        b
    }

    // create new element with one post at xx,yy, to be dragged out
    pub fn new(xx: i32, yy: i32, flags: u32, n_nodes: usize) -> Self {
        ElmBase::init(xx, yy, xx, yy, flags, n_nodes)
    }

    // create from undump
    pub fn from_dump(xa: i32, ya: i32, xb: i32, yb: i32, flags: u32, n_nodes: usize) -> Self {
        ElmBase::init(xa, ya, xb, yb, flags, n_nodes)
    }

    // reallocate node arrays when post/internal counts change
    pub fn alloc_nodes(&mut self, n: usize) {
        if self.nodes.len() != n {
            self.nodes = vec![0; n];
            self.volts = vec![0.0; n];
        }
    }

    pub fn set_points_inner(&mut self) {
        self.dx = self.x2 - self.x;
        self.dy = self.y2 - self.y;
        self.dn = ((self.dx * self.dx + self.dy * self.dy) as f64).sqrt();
        if self.dn == 0.0 {
            self.dpx1 = 0.0;
            self.dpy1 = 0.0;
        } else {
            self.dpx1 = self.dy as f64 / self.dn;
            self.dpy1 = -(self.dx as f64) / self.dn;
        }
        self.dsign = if self.dy == 0 {
            sign(self.dx)
        } else {
            sign(self.dy)
        };
        self.point1 = Pt::new(self.x, self.y);
        self.point2 = Pt::new(self.x2, self.y2);
    }

    pub fn calc_leads(&mut self, len: f64) {
        if self.dn < len || len == 0.0 {
            self.lead1 = self.point1;
            self.lead2 = self.point2;
            return;
        }
        self.lead1 = interp_point(self.point1, self.point2, (self.dn - len) / (2.0 * self.dn));
        self.lead2 = interp_point(self.point1, self.point2, (self.dn + len) / (2.0 * self.dn));
    }

    pub fn set_bbox(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let (x1, x2) = if x1 > x2 { (x2, x1) } else { (x1, x2) };
        let (y1, y2) = if y1 > y2 { (y2, y1) } else { (y1, y2) };
        self.bounding_box = Rect::new(x1, y1, x2 - x1 + 1, y2 - y1 + 1);
    }

    // set bounding box from p1 to p2 with width w (Java setBbox(p1,p2,w))
    pub fn set_bbox_w(&mut self, p1: Pt, p2: Pt, w: f64) {
        self.set_bbox(p1.x, p1.y, p2.x, p2.y);
        let dpx = (self.dpx1 * w) as i32;
        let dpy = (self.dpy1 * w) as i32;
        self.adjust_bbox(p1.x + dpx, p1.y + dpy, p1.x - dpx, p1.y - dpy);
    }

    pub fn adjust_bbox(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let (x1, x2) = if x1 > x2 { (x2, x1) } else { (x1, x2) };
        let (y1, y2) = if y1 > y2 { (y2, y1) } else { (y1, y2) };
        let x1 = self.bounding_box.x.min(x1);
        let y1 = self.bounding_box.y.min(y1);
        let x2 = (self.bounding_box.x + self.bounding_box.w).max(x2);
        let y2 = (self.bounding_box.y + self.bounding_box.h).max(y2);
        self.bounding_box = Rect::new(x1, y1, x2 - x1, y2 - y1);
    }
}

pub trait CircuitElm: Any {
    fn base(&self) -> &ElmBase;
    fn base_mut(&mut self) -> &mut ElmBase;
    fn as_any_mut(&mut self) -> &mut dyn Any;

    fn kind(&self) -> ElmKind;

    // dump type: ASCII char code (<128) or numeric code
    fn dump_type(&self) -> u32;

    // extra dump tokens after flags (space separated); default none
    fn dump_extra(&self) -> String {
        String::new()
    }

    fn default_flags(&self) -> u32 {
        0
    }
    fn dump_flags(&self) -> u32 {
        self.base().flags
    }

    // ---- simulation contract ----
    fn non_linear(&self) -> bool {
        false
    }
    fn post_count(&self) -> usize {
        2
    }
    fn internal_node_count(&self) -> usize {
        0
    }
    fn voltage_source_count(&self) -> usize {
        0
    }
    fn set_voltage_source(&mut self, _n: usize, v: usize) {
        self.base_mut().volt_source = v;
    }
    fn set_node(&mut self, p: usize, n: usize) {
        self.base_mut().nodes[p] = n;
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        true
    }
    fn connection_node_count(&self) -> usize {
        self.post_count()
    }
    fn connection_node(&self, n: usize) -> usize {
        self.base().nodes[n]
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        false
    }
    fn is_wire(&self) -> bool {
        false
    }
    fn is_graphic(&self) -> bool {
        false
    }

    fn stamp(&mut self, _cx: &mut Cx) {}
    fn start_iteration(&mut self, _cx: &mut Cx) {}
    fn do_step(&mut self, _cx: &mut Cx) {}
    fn step_finished(&mut self, _cx: &mut Cx) {}

    fn set_current(&mut self, _vn: usize, c: f64) {
        self.base_mut().current = c;
    }
    fn get_current(&self) -> f64 {
        self.base().current
    }
    fn calculate_current(&mut self) {}
    fn set_node_voltage(&mut self, n: usize, v: f64) {
        self.base_mut().volts[n] = v;
        self.calculate_current();
    }
    fn get_voltage_diff(&self) -> f64 {
        let b = self.base();
        b.volts[0] - b.volts[1]
    }
    fn get_power(&self) -> f64 {
        self.get_voltage_diff() * self.get_current()
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        if n == 0 && self.post_count() == 2 {
            -self.get_current()
        } else {
            self.get_current()
        }
    }
    fn reset(&mut self) {
        let n = self.post_count() + self.internal_node_count();
        let b = self.base_mut();
        for i in 0..b.volts.len().min(n) {
            b.volts[i] = 0.0;
        }
        b.cur_count = 0.0;
    }
    fn update_models(&mut self) {}
    // Java CurrentElm.setBroken / CapacitorElm.shorted, used by validateCircuit
    fn set_broken(&mut self, _b: bool) {}
    fn shorted(&mut self) {}

    // ---- geometry ----
    fn get_post(&self, n: usize) -> Pt {
        let b = self.base();
        if n == 0 {
            b.point1
        } else {
            b.point2
        }
    }
    fn get_node_at_point(&self, xp: i32, yp: i32) -> usize {
        let b = self.base();
        if self.post_count() == 2 {
            return if b.x == xp && b.y == yp { 0 } else { 1 };
        }
        for i in 0..self.post_count() {
            let p = self.get_post(i);
            if p.x == xp && p.y == yp {
                return i;
            }
        }
        0
    }
    fn set_points(&mut self) {
        self.base_mut().set_points_inner();
    }
    // called while dragging out a new element
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        let mut xx = grid.snap(xx);
        let mut yy = grid.snap(yy);
        let (x, y) = (self.base().x, self.base().y);
        if self.base().no_diagonal {
            if (x - xx).abs() < (y - yy).abs() {
                xx = x;
            } else {
                yy = y;
            }
        }
        let b = self.base_mut();
        b.x2 = xx;
        b.y2 = yy;
        b.set_points_inner();
    }
    fn move_by(&mut self, dx: i32, dy: i32) {
        let b = self.base_mut();
        b.x += dx;
        b.y += dy;
        b.x2 += dx;
        b.y2 += dy;
        b.bounding_box.translate(dx, dy);
        b.set_points_inner();
    }
    fn move_point(&mut self, n: usize, dx: i32, dy: i32) {
        let b = self.base_mut();
        let (oldx, oldy, oldx2, oldy2) = (b.x, b.y, b.x2, b.y2);
        if n == 0 {
            b.x += dx;
            b.y += dy;
        } else {
            b.x2 += dx;
            b.y2 += dy;
        }
        if b.x == b.x2 && b.y == b.y2 {
            b.x = oldx;
            b.y = oldy;
            b.x2 = oldx2;
            b.y2 = oldy2;
        }
        b.set_points_inner();
    }
    fn flip_posts(&mut self) {
        let b = self.base_mut();
        let (oldx, oldy) = (b.x, b.y);
        b.x = b.x2;
        b.y = b.y2;
        b.x2 = oldx;
        b.y2 = oldy;
        b.set_points_inner();
    }
    fn creation_failed(&self) -> bool {
        let b = self.base();
        b.x == b.x2 && b.y == b.y2
    }
    fn set_position(&mut self, x: i32, y: i32, x2: i32, y2: i32) {
        let b = self.base_mut();
        b.x = x;
        b.y = y;
        b.x2 = x2;
        b.y2 = y2;
        b.set_points_inner();
    }

    // ---- drawing ----
    // &mut because Java draw() updates the bounding box used for selection
    fn draw(&mut self, _g: &mut DrawCtx) {}

    fn needs_highlight(&self) -> bool {
        let b = self.base();
        b.mouse_elm || b.selected
    }

    fn get_voltage_color(&self, g: &DrawCtx, volts: f64) -> Color {
        if self.needs_highlight() {
            return Color::CYAN;
        }
        if !g.show_volts {
            return g.white_color();
        }
        let mut c = ((volts + g.voltage_range) * 31.0 / (g.voltage_range * 2.0)) as i32;
        if c < 0 {
            c = 0;
        }
        if c >= 32 {
            c = 31;
        }
        g.color_scale[c as usize]
    }

    fn set_voltage_color(&self, g: &mut DrawCtx, volts: f64) {
        let c = self.get_voltage_color(g, volts);
        g.g.set_color(c);
    }

    fn set_power_color(&self, g: &mut DrawCtx) {
        if !g.show_power {
            return;
        }
        self.set_power_color_w(g, self.get_power());
    }

    fn set_power_color_w(&self, g: &mut DrawCtx, w0: f64) {
        if !g.show_power {
            return;
        }
        if self.needs_highlight() {
            g.g.set_color(Color::CYAN);
            return;
        }
        let w0 = w0 * g.power_mult;
        let mut i = (16.0 + 16.0 * -w0) as i32;
        if i < 0 {
            i = 0;
        }
        if i >= 32 {
            i = 31;
        }
        g.g.set_color(g.color_scale[i as usize]);
    }

    fn set_conductance_color(&self, g: &mut DrawCtx, w0: f64) {
        let w0 = w0 * g.power_mult;
        let mut w = if w0 < 0.0 { -w0 } else { w0 };
        if w > 1.0 {
            w = 1.0;
        }
        let rg = (w * 255.0) as u8;
        g.g.set_color(Color::new(rg, rg, rg));
    }

    fn draw_2_leads(&self, g: &mut DrawCtx) {
        let b = self.base();
        self.set_voltage_color(g, b.volts[0]);
        draw_thick_line(g, b.point1, b.lead1);
        self.set_voltage_color(g, b.volts[1]);
        draw_thick_line(g, b.lead2, b.point2);
    }

    // update dot positions (curcount) for current animation
    fn update_dot_count_cur(&self, g: &DrawCtx, cur: f64, cc: f64) -> f64 {
        if !g.sim_running {
            return cc;
        }
        let mut cadd = cur * g.current_mult;
        cadd %= 8.0;
        cc + cadd
    }

    fn update_dot_count(&mut self, g: &DrawCtx) {
        let (cur, cc) = (self.get_current(), self.base().cur_count);
        self.base_mut().cur_count = self.update_dot_count_cur(g, cur, cc);
    }

    fn draw_dots(&self, g: &mut DrawCtx, pa: Pt, pb: Pt, mut pos: f64) {
        if !g.sim_running || pos == 0.0 || !g.show_dots {
            return;
        }
        let dx = pb.x - pa.x;
        let dy = pb.y - pa.y;
        let dn = ((dx * dx + dy * dy) as f64).sqrt();
        if dn == 0.0 {
            return;
        }
        g.g.set_color(if g.convention { Color::YELLOW } else { Color::CYAN });
        let ds = 16.0;
        pos %= ds;
        if pos < 0.0 {
            pos += ds;
        }
        let mut di = pos;
        while di < dn {
            let x0 = (pa.x as f64 + di * dx as f64 / dn) as i32;
            let y0 = (pa.y as f64 + di * dy as f64 / dn) as i32;
            g.g.fill_rect(x0 - 2, y0 - 2, 4, 4);
            di += ds;
        }
    }

    fn do_dots(&mut self, g: &mut DrawCtx) {
        self.update_dot_count(g);
        if g.drag_elm_active {
            return;
        }
        let b = self.base();
        let (p1, p2) = (b.point1, b.point2);
        let cc = b.cur_count;
        self.draw_dots(g, p1, p2, cc);
    }

    fn do_adjust(&mut self) {}

    // ---- info / scopes ----
    fn get_info(&self, _arr: &mut Vec<String>) {}
    fn get_basic_info(&self, arr: &mut Vec<String>) {
        arr.push(format!("I = {}", get_current_d_text(self.get_current())));
        arr.push(format!("Vd = {}", get_voltage_d_text(self.get_voltage_diff())));
    }
    fn get_scope_text(&self) -> String {
        let mut info = Vec::new();
        self.get_info(&mut info);
        info.first().cloned().unwrap_or_default()
    }
    fn get_scope_value(&self, x: usize) -> f64 {
        if x == VAL_CURRENT {
            self.get_current()
        } else if x == VAL_POWER {
            self.get_power()
        } else {
            self.get_voltage_diff()
        }
    }
    fn get_scope_units(&self, x: usize) -> usize {
        if x == VAL_CURRENT {
            UNITS_A
        } else if x == VAL_POWER {
            UNITS_W
        } else {
            UNITS_V
        }
    }
    fn can_view_in_scope(&self) -> bool {
        self.post_count() <= 2
    }

    // ---- editing ----
    fn get_edit_info(&self, _n: usize) -> Option<EditInfo> {
        None
    }
    // returns true if dialog should be rebuilt (newDialog)
    fn set_edit_value(&mut self, _n: usize, _v: &EditValue) -> bool {
        false
    }

    // ---- drawing helpers for values/posts ----
    fn draw_values(&self, g: &mut DrawCtx, s: &str, hs: f64) {
        if s.is_empty() {
            return;
        }
        let sz = g.font_size;
        let w = g.g.text_width(s, sz);
        g.g.set_color(g.white_color());
        let ya = (sz / 2.0) as i32;
        let b = self.base();
        let (xc, yc) = if self.values_at_end() {
            (b.x2, b.y2)
        } else {
            ((b.x2 + b.x) / 2, (b.y2 + b.y) / 2)
        };
        let dpx = (b.dpx1 * hs) as i32;
        let dpy = (b.dpy1 * hs) as i32;
        if dpx == 0 {
            g.g
                .text(s, (xc - (w as i32) / 2) as f64, (yc - dpy.abs() - 2) as f64, sz);
        } else {
            let mut xx = xc + dpx.abs() + 2;
            if self.is_voltage_like() || (b.x < b.x2 && b.y > b.y2) {
                xx = xc - (w as i32 + dpx.abs() + 2);
            }
            g.g.text(s, xx as f64, (yc + dpy + ya) as f64, sz);
        }
    }
    // Java: RailElm/SweepElm draw value at x2,y2
    fn values_at_end(&self) -> bool {
        false
    }
    // Java special-cases VoltageElm text placement
    fn is_voltage_like(&self) -> bool {
        false
    }

    fn draw_posts(&self, g: &mut DrawCtx) {
        if !g.drag_elm_active && !self.needs_highlight() {
            return;
        }
        if g.drag_row_col {
            return;
        }
        for i in 0..self.post_count() {
            let p = self.get_post(i);
            draw_post(g, p);
        }
    }

    fn dump_model(&mut self, _models: &mut crate::elm::models::ModelRegistry) -> Option<String> {
        None
    }

    // reset per-element model dumped flags before a dump pass (Java statics)
    fn clear_dumped_flags(&mut self) {}
}

pub fn draw_post(g: &mut DrawCtx, pt: Pt) {
    g.g.set_color(g.white_color());
    g.g.fill_oval(pt.x - 3, pt.y - 3, 7, 7);
}

pub fn draw_thick_line(g: &mut DrawCtx, a: Pt, b: Pt) {
    g.g.set_line_width(3.0);
    g.g.line(a.x, a.y, b.x, b.y);
    g.g.set_line_width(1.0);
}

pub fn draw_thick_circle(g: &mut DrawCtx, cx: i32, cy: i32, r: f64) {
    g.g.set_line_width(3.0);
    g.g.stroke_circle(cx, cy, r);
    g.g.set_line_width(1.0);
}

// port of CircuitElm.drawCoil: series of semicircle arcs from p1 to p2.
// hs sign flips the arcs to the other side of the axis.
pub fn draw_coil(g: &mut DrawCtx, hs: f64, p1: Pt, p2: Pt) {
    let dx = (p2.x - p1.x) as f64;
    let dy = (p2.y - p1.y) as f64;
    let len = (dx * dx + dy * dy).sqrt();
    if len == 0.0 {
        return;
    }
    let alpha = dy.atan2(dx);
    let ux = (dx / len, dy / len);
    let loop_ct = (len / 11.0).ceil().max(1.0);
    g.g.set_line_width(3.0);
    let (a0, a1) = if hs > 0.0 {
        (alpha + std::f64::consts::PI, alpha + 2.0 * std::f64::consts::PI)
    } else {
        (alpha - 2.0 * std::f64::consts::PI, alpha - std::f64::consts::PI)
    };
    for i in 0..(loop_ct as i32) {
        let c = len * (i as f64 + 0.5) / loop_ct;
        let r = len / (2.0 * loop_ct);
        let cxw = p1.x as f64 + ux.0 * c;
        let cyw = p1.y as f64 + ux.1 * c;
        g.g.arc(cxw, cyw, r, a0, a1);
    }
    g.g.set_line_width(1.0);
}

pub fn draw_thick_polygon(g: &mut DrawCtx, pts: &[Pt]) {
    g.g.set_line_width(3.0);
    g.g.polyline(pts);
    g.g.set_line_width(1.0);
}

// arrow polygon pointing from a to b (Java calcArrow)
pub fn calc_arrow(a: Pt, b: Pt, al: f64, aw: f64) -> Vec<Pt> {
    let adx = (b.x - a.x) as f64;
    let ady = (b.y - a.y) as f64;
    let l = (adx * adx + ady * ady).sqrt();
    let (p1, p2) = crate::geom::interp_point2(a, b, 1.0 - al / l, aw);
    vec![b, p1, p2]
}
