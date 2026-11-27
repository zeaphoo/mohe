//! Main egui application: canvas, input, simulation loop (port of CirSim's
//! mouse handling + updateCircuit loop, Phase 1 subset).

use circuit_core::color::Color;
use circuit_core::draw::DrawCtx;
use circuit_core::dump::{dump_elm, fmt_f64, read_circuit};
use circuit_core::elm::adc::ADCElm;
use circuit_core::elm::adder::{FullAdderElm, HalfAdderElm};
use circuit_core::elm::ammeter::AmmeterElm;
use circuit_core::elm::am::AMElm;
use circuit_core::elm::analogswitch::{AnalogSwitch2Elm, AnalogSwitchElm};
use circuit_core::elm::antenna::AntennaElm;
use circuit_core::elm::audio::{AudioInputElm, AudioOutputElm};
use circuit_core::elm::box_elm::BoxElm;
use circuit_core::elm::capacitor::{CapacitorElm, PolarCapacitorElm};
use circuit_core::elm::cc2::{CC2Elm, CC2NegElm};
use circuit_core::elm::comparator::ComparatorElm;
use circuit_core::elm::composite::CustomCompositeElm;
use circuit_core::elm::controlled::{CCCSElm, CCVSElm, VCCSElm, VCVSElm};
use circuit_core::elm::counter::CounterElm;
use circuit_core::elm::crystal::CrystalElm;
use circuit_core::elm::current::CurrentElm;
use circuit_core::elm::customlogic::CustomLogicElm;
use circuit_core::elm::dac::DACRealElm;
use circuit_core::elm::darlington::DarlingtonElm;
use circuit_core::elm::datarecorder::DataRecorderElm;
use circuit_core::elm::dcmotor::DcMotorElm;
use circuit_core::elm::dflipflop::DFlipFlopElm;
use circuit_core::elm::diac::DiacElm;
use circuit_core::elm::diode::{DiodeElm, LedElm, ZenerElm};
use circuit_core::elm::fm::FMElm;
use circuit_core::elm::fuse::FuseElm;
use circuit_core::elm::gate::{GateElm, GateKind};
use circuit_core::elm::ground::GroundElm;
use circuit_core::elm::inductor::InductorElm;
use circuit_core::elm::inverter::InverterElm;
use circuit_core::elm::jfet::JfetElm;
use circuit_core::elm::jkflipflop::JKFlipFlopElm;
use circuit_core::elm::labelednode::LabeledNodeElm;
use circuit_core::elm::lamp::LampElm;
use circuit_core::elm::latch::LatchElm;
use circuit_core::elm::ldr::LDRElm;
use circuit_core::elm::ledarray::LedArrayElm;
use circuit_core::elm::logicinput::LogicInputElm;
use circuit_core::elm::logicoutput::LogicOutputElm;
use circuit_core::elm::mbbswitch::MBBSwitchElm;
use circuit_core::elm::memristor::MemristorElm;
use circuit_core::elm::monostable::MonostableElm;
use circuit_core::elm::mosfet::MosfetElm;
use circuit_core::elm::mux::{DeMultiplexerElm, MultiplexerElm};
use circuit_core::elm::noise::NoiseElm;
use circuit_core::elm::ohmmeter::OhmMeterElm;
use circuit_core::elm::opamp::OpAmpElm;
use circuit_core::elm::opampreal::OpAmpRealElm;
use circuit_core::elm::optocoupler::OptocouplerElm;
use circuit_core::elm::ota::OTAElm;
use circuit_core::elm::output::OutputElm;
use circuit_core::elm::phasecomp::PhaseCompElm;
use circuit_core::elm::pot::PotElm;
use circuit_core::elm::probe::ProbeElm;
use circuit_core::elm::rail::RailElm;
use circuit_core::elm::relay::{RelayElm, TimeDelayRelayElm};
use circuit_core::elm::resistor::ResistorElm;
use circuit_core::elm::ringcounter::RingCounterElm;
use circuit_core::elm::schmitt::{InvertingSchmittElm, SchmittElm};
use circuit_core::elm::scope_elm::ScopeElmElm;
use circuit_core::elm::scr::SCRElm;
use circuit_core::elm::seqgen::SeqGenElm;
use circuit_core::elm::sevenseg::SevenSegElm;
use circuit_core::elm::sevensegdecoder::SevenSegDecoderElm;
use circuit_core::elm::shift::{PisoShiftElm, SipoShiftElm};
use circuit_core::elm::sparkgap::SparkGapElm;
use circuit_core::elm::sram::SRAMElm;
use circuit_core::elm::stoptrigger::StopTriggerElm;
use circuit_core::elm::sweep::SweepElm;
use circuit_core::elm::switch_elm::{PushSwitchElm, Switch2Elm, SwitchElm};
use circuit_core::elm::testpoint::TestPointElm;
use circuit_core::elm::text_elm::TextElm;
use circuit_core::elm::tflipflop::TFlipFlopElm;
use circuit_core::elm::thermistor::ThermistorNTCElm;
use circuit_core::elm::timer::TimerElm;
use circuit_core::elm::transformer::{CustomTransformerElm, TappedTransformerElm, TransformerElm};
use circuit_core::elm::transistor::TransistorElm;
use circuit_core::elm::transline::TransLineElm;
use circuit_core::elm::triac::TriacElm;
use circuit_core::elm::triode::TriodeElm;
use circuit_core::elm::tristrate::TriStateElm;
use circuit_core::elm::tunnel_diode::TunnelDiodeElm;
use circuit_core::elm::varactor::VaractorElm;
use circuit_core::elm::varrail::VarRailElm;
use circuit_core::elm::vco::VCOElm;
use circuit_core::elm::voltage::{VoltageElm, WF_AC, WF_DC, WF_SQUARE};
use circuit_core::elm::wire::WireElm;
use circuit_core::elm::{CircuitElm, ElmKind};
use circuit_core::geom::Grid;
use circuit_core::sim::Simulator;
use egui::{Color32, Pos2, Rect, Vec2};

use crate::backend::EguiBackend;
use crate::edit_dialog::{self, EditState};
use crate::examples::{ExampleNode, Examples};
use crate::menus;
use crate::scopes::Scope;
use crate::undo::UndoStack;

#[derive(Clone, Copy, PartialEq)]
pub enum NewKind {
    Wire,
    Ground,
    Resistor,
    Capacitor,
    PolarCapacitor,
    Inductor,
    Switch,
    Switch2,
    PushSwitch,
    VoltageDc,
    VoltageAc,
    Clock,
    Current,
    Diode,
    Led,
    Zener,
    Npn,
    Pnp,
    NMosfet,
    PMosfet,
    OpAmp,
    And,
    Nand,
    Or,
    Nor,
    Xor,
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
    NpnDarlington,
    PnpDarlington,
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
    Cc2Neg,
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
    DFlipFlop,
    JkFlipFlop,
    TFlipFlop,
    Latch,
    Counter,
    RingCounter,
    SevenSeg,
    SevenSegDecoder,
    Mux,
    Demux,
    PisoShift,
    SipoShift,
    SeqGen,
    HalfAdder,
    FullAdder,
    TriState,
    Sram,
    Adc,
    Dac,
    Inverter,
    LogicInput,
    LogicOutput,
    LabeledNode,
    Text,
    Box,
    ScopeElm,
    // ---- P4 ----
    CustomLogic,
    CustomComposite,
    AudioInput,
    AudioOutput,
}

impl NewKind {
    pub fn label(self) -> &'static str {
        match self {
            NewKind::Wire => "Wire",
            NewKind::Ground => "Ground",
            NewKind::Resistor => "Resistor",
            NewKind::Capacitor => "Capacitor",
            NewKind::PolarCapacitor => "Polarized Capacitor",
            NewKind::Inductor => "Inductor",
            NewKind::Switch => "Switch",
            NewKind::Switch2 => "SPDT Switch",
            NewKind::PushSwitch => "Push Switch",
            NewKind::VoltageDc => "DC Voltage Source",
            NewKind::VoltageAc => "AC Voltage Source",
            NewKind::Clock => "Clock",
            NewKind::Current => "Current Source",
            NewKind::Diode => "Diode",
            NewKind::Led => "LED",
            NewKind::Zener => "Zener Diode",
            NewKind::Npn => "Transistor (NPN)",
            NewKind::Pnp => "Transistor (PNP)",
            NewKind::NMosfet => "MOSFET (N)",
            NewKind::PMosfet => "MOSFET (P)",
            NewKind::OpAmp => "Op-Amp",
            NewKind::And => "AND Gate",
            NewKind::Nand => "NAND Gate",
            NewKind::Or => "OR Gate",
            NewKind::Nor => "NOR Gate",
            NewKind::Xor => "XOR Gate",
            NewKind::Probe => "Probe",
            NewKind::Output => "Output",
            NewKind::Rail => "Voltage Rail",
            NewKind::VarRail => "Var. Voltage Rail",
            NewKind::Sweep => "Sweep Voltage Source",
            NewKind::Noise => "Noise Generator",
            NewKind::Antenna => "Antenna Input",
            NewKind::Ammeter => "Ammeter",
            NewKind::OhmMeter => "Ohm Meter",
            NewKind::TestPoint => "Test Point",
            NewKind::StopTrigger => "Stop Trigger",
            NewKind::DataRecorder => "Data Export",
            NewKind::Fuse => "Fuse",
            NewKind::Lamp => "Incandescent Lamp",
            NewKind::Pot => "Potentiometer",
            NewKind::SparkGap => "Spark Gap",
            NewKind::Memristor => "Memristor",
            NewKind::Thermistor => "Thermistor (NTC)",
            NewKind::Ldr => "Photoresistor (LDR)",
            NewKind::Crystal => "Crystal",
            NewKind::TransLine => "Transmission Line",
            NewKind::MbbSwitch => "Make-Before-Break Switch",
            NewKind::AnalogSwitch => "Analog Switch",
            NewKind::AnalogSwitch2 => "Analog Switch (SPDT)",
            NewKind::NJfet => "JFET (N)",
            NewKind::PJfet => "JFET (P)",
            NewKind::Scr => "Silicon-Controlled Rectifier",
            NewKind::Triac => "TRIAC",
            NewKind::Diac => "DIAC",
            NewKind::TunnelDiode => "Tunnel Diode",
            NewKind::Varactor => "Varactor",
            NewKind::NpnDarlington => "Darlington Pair (NPN)",
            NewKind::PnpDarlington => "Darlington Pair (PNP)",
            NewKind::Triode => "Triode",
            NewKind::Transformer => "Transformer",
            NewKind::TappedTransformer => "Tapped Transformer",
            NewKind::CustomTransformer => "Custom Transformer",
            NewKind::Relay => "Relay",
            NewKind::TimeDelayRelay => "Time Delay Relay",
            NewKind::DcMotor => "DC Motor",
            NewKind::Optocoupler => "Opto-Coupler",
            NewKind::LedArray => "LED Array",
            NewKind::OpAmpReal => "Op-Amp (real)",
            NewKind::Comparator => "Comparator",
            NewKind::Ota => "OTA",
            NewKind::Cc2 => "Current Conveyor (CCII+)",
            NewKind::Cc2Neg => "Current Conveyor (CCII-)",
            NewKind::Vcvs => "VCVS",
            NewKind::Vccs => "VCCS",
            NewKind::Ccvs => "CCVS",
            NewKind::Cccs => "CCCS",
            NewKind::Schmitt => "Schmitt Trigger",
            NewKind::InvertingSchmitt => "Inverting Schmitt Trigger",
            NewKind::Monostable => "Monostable",
            NewKind::Vco => "VCO",
            NewKind::PhaseComp => "Phase Comparator",
            NewKind::Timer => "555 Timer",
            NewKind::Am => "AM Source",
            NewKind::Fm => "FM Source",
            NewKind::DFlipFlop => "D Flip-Flop",
            NewKind::JkFlipFlop => "JK Flip-Flop",
            NewKind::TFlipFlop => "T Flip-Flop",
            NewKind::Latch => "Latch",
            NewKind::Counter => "Counter",
            NewKind::RingCounter => "Decade Counter",
            NewKind::SevenSeg => "7-Segment LED Display",
            NewKind::SevenSegDecoder => "7-Segment Decoder",
            NewKind::Mux => "Multiplexer",
            NewKind::Demux => "DeMultiplexer",
            NewKind::PisoShift => "Shift Register (PISO)",
            NewKind::SipoShift => "Shift Register (SIPO)",
            NewKind::SeqGen => "Sequence Generator",
            NewKind::HalfAdder => "Half Adder",
            NewKind::FullAdder => "Full Adder",
            NewKind::TriState => "Tri-State Buffer",
            NewKind::Sram => "Static RAM",
            NewKind::Adc => "ADC",
            NewKind::Dac => "DAC",
            NewKind::Inverter => "Logic Inverter",
            NewKind::LogicInput => "Logic Input",
            NewKind::LogicOutput => "Logic Output",
            NewKind::LabeledNode => "Labeled Node",
            NewKind::Text => "Text",
            NewKind::Box => "Box",
            NewKind::ScopeElm => "Scope Input",
            NewKind::CustomLogic => "Custom Logic",
            NewKind::CustomComposite => "Custom Composite",
            NewKind::AudioInput => "Audio Input",
            NewKind::AudioOutput => "Audio Output",
        }
    }
}

enum Drag {
    Pan {
        start: Pos2,
        pan0: [f64; 2],
    },
    Post {
        elm: usize,
        post: usize,
        last: (i32, i32),
        snapshot: String,
        moved: bool,
    },
    Elms {
        start: (i32, i32),
        applied: (i32, i32),
        snapshot: String,
        moved: bool,
    },
    Rect {
        start: Pos2,
    },
    PendingOut {
        start: (i32, i32),
    },
}

pub struct CircuitApp {
    pub sim: Simulator,
    pub zoom: f64,
    pub pan: [f64; 2],
    pub pending_kind: Option<NewKind>,
    pub pending: Option<Box<dyn CircuitElm>>,
    pub selection: Vec<usize>,
    drag: Option<Drag>,
    pub undo: UndoStack,
    pub edit: Option<EditState>,
    pub scopes: Vec<Scope>,
    pub examples: Examples,
    pub status: String,
    pub last_wall_ms: u64,
    pub convention: bool,
    pub euro_resistor: bool,
    pub euro_gate: bool,
    pub printable: bool,
    pub context_menu: Option<(usize, Pos2)>,
    pub dialog: Option<crate::text_dialogs::DialogState>,
    pub locale: crate::locale::Locale,
    pub locale_name: String,
}

impl CircuitApp {
    /// Default UI language: Chinese in the browser (the embedded CJK font
    /// always renders it), English on desktop unless the user switches.
    const DEFAULT_LOCALE: &'static str = if cfg!(target_arch = "wasm32") { "zh" } else { "en" };

    pub fn new() -> Self {
        let examples = Examples::load();
        let mut app = CircuitApp {
            sim: Simulator::new(),
            zoom: 1.0,
            pan: [40.0, 40.0],
            pending_kind: None,
            pending: None,
            selection: Vec::new(),
            drag: None,
            undo: UndoStack::new(),
            edit: None,
            scopes: Vec::new(),
            examples,
            status: String::new(),
            last_wall_ms: 0,
            convention: true,
            euro_resistor: false,
            euro_gate: false,
            printable: false,
            context_menu: None,
            dialog: None,
            locale: crate::locale::Locale::load(Self::DEFAULT_LOCALE),
            locale_name: Self::DEFAULT_LOCALE.to_string(),
        };
        // load first highlighted example (Java default circuit)
        if let Some(file) = find_default(&app.examples.root) {
            if let Some(text) = app.examples.read_circuit(&file) {
                let _ = app.sim.load_circuit(&text);
                app.load_scopes_from_lines();
            }
        }
        app
    }

    // ---- coordinate helpers ----
    pub fn to_screen(&self, wx: f64, wy: f64) -> (f32, f32) {
        (
            (wx * self.zoom + self.pan[0]) as f32,
            (wy * self.zoom + self.pan[1]) as f32,
        )
    }
    pub fn to_world(&self, sx: f32, sy: f32) -> (f64, f64) {
        (
            (sx as f64 - self.pan[0]) / self.zoom,
            (sy as f64 - self.pan[1]) / self.zoom,
        )
    }
    fn grid(&self) -> Grid {
        Grid::new(self.sim.grid_size())
    }
    fn snap_pt(&self, wx: f64, wy: f64) -> (i32, i32) {
        let g = self.grid();
        (g.snap(wx as i32), g.snap(wy as i32))
    }

    // ---- circuit mutation helpers ----
    pub fn push_undo(&mut self) {
        self.sync_scope_lines();
        let s = self.sim.dump();
        self.undo.push(s);
    }

    // Java dumps active scopes as 'o' lines; keep sim.scope_lines in sync
    // with the runtime scope list so any dump (undo, export) includes them.
    pub fn sync_scope_lines(&mut self) {
        self.sim.scope_lines = self
            .scopes
            .iter()
            .filter_map(|s| s.dump_line())
            .collect();
    }

    pub fn dump_full(&mut self) -> String {
        self.sync_scope_lines();
        self.sim.dump()
    }

    // rebuild runtime scopes from 'o' lines of the loaded circuit
    pub fn load_scopes_from_lines(&mut self) {
        self.scopes = self
            .sim
            .scope_lines
            .iter()
            .filter_map(|l| Scope::from_o_line(l, &self.sim))
            .collect();
    }

    pub fn restore(&mut self, text: &str) {
        if self.sim.load_circuit(text).is_ok() {
            self.selection.clear();
            self.load_scopes_from_lines();
            self.pending = None;
        }
    }

    pub fn do_undo(&mut self) {
        let cur = self.sim.dump();
        if let Some(prev) = self.undo.undo(cur) {
            self.restore(&prev);
        }
    }
    pub fn do_redo(&mut self) {
        let cur = self.sim.dump();
        if let Some(next) = self.undo.redo(cur) {
            self.restore(&next);
        }
    }

    pub fn new_circuit(&mut self) {
        self.push_undo();
        self.sim = Simulator::new();
        self.selection.clear();
        self.scopes.clear();
        self.edit = None;
    }

    // Java CirSim.resetAction
    pub fn reset_action(&mut self) {
        self.sim.need_analyze = true;
        if self.sim.cx.t == 0.0 {
            self.sim.sim_running = true;
        }
        self.sim.cx.t = 0.0;
        self.sim.time_step_accum = 0.0;
        self.sim.time_step_count = 0;
        for e in &mut self.sim.elms {
            e.reset();
        }
        for s in &mut self.scopes {
            s.reset_graph();
        }
    }

    pub fn load_text(&mut self, text: &str) {
        self.push_undo();
        match self.sim.load_circuit(text) {
            Ok(()) => {
                self.selection.clear();
                self.load_scopes_from_lines();
                self.edit = None;
                self.status = self.locale.tr("circuit loaded");
            }
            Err(e) => self.status = format!("load error: {e}"),
        }
    }

    pub fn start_add(&mut self, k: NewKind) {
        self.pending_kind = Some(k);
        self.pending = None;
    }

    fn create_new(&mut self, k: NewKind, x: i32, y: i32) -> Box<dyn CircuitElm> {
        match k {
            NewKind::Wire => Box::new(WireElm::new(x, y)),
            NewKind::Ground => Box::new(GroundElm::new(x, y, 0)),
            NewKind::Resistor => Box::new(ResistorElm::new(x, y)),
            NewKind::Capacitor => Box::new(CapacitorElm::new(x, y)),
            NewKind::PolarCapacitor => Box::new(PolarCapacitorElm::new(x, y)),
            NewKind::Inductor => Box::new(InductorElm::new(x, y)),
            NewKind::Switch => Box::new(SwitchElm::new(x, y)),
            NewKind::Switch2 => Box::new(Switch2Elm::new(x, y)),
            NewKind::PushSwitch => Box::new(PushSwitchElm::new(x, y)),
            NewKind::VoltageDc => Box::new(VoltageElm::new(x, y, WF_DC)),
            NewKind::VoltageAc => Box::new(VoltageElm::new(x, y, WF_AC)),
            NewKind::Clock => Box::new(VoltageElm::new(x, y, WF_SQUARE)),
            NewKind::Current => Box::new(CurrentElm::new(x, y)),
            NewKind::Diode => Box::new(DiodeElm::new(x, y, &mut self.sim.models)),
            NewKind::Led => Box::new(LedElm::new(x, y, &mut self.sim.models)),
            NewKind::Zener => Box::new(ZenerElm::new(x, y, &mut self.sim.models)),
            NewKind::Npn => Box::new(TransistorElm::new(x, y, false, &mut self.sim.models)),
            NewKind::Pnp => Box::new(TransistorElm::new(x, y, true, &mut self.sim.models)),
            NewKind::NMosfet => Box::new(MosfetElm::new(x, y, false)),
            NewKind::PMosfet => Box::new(MosfetElm::new(x, y, true)),
            NewKind::OpAmp => Box::new(OpAmpElm::new(x, y, false)),
            NewKind::And => Box::new(GateElm::new(x, y, GateKind::And, false)),
            NewKind::Nand => Box::new(GateElm::new(x, y, GateKind::Nand, false)),
            NewKind::Or => Box::new(GateElm::new(x, y, GateKind::Or, false)),
            NewKind::Nor => Box::new(GateElm::new(x, y, GateKind::Nor, false)),
            NewKind::Xor => Box::new(GateElm::new(x, y, GateKind::Xor, false)),
            NewKind::Probe => Box::new(ProbeElm::new(x, y)),
            NewKind::Output => Box::new(OutputElm::new(x, y)),
            NewKind::Rail => Box::new(RailElm::new(x, y)),
            NewKind::VarRail => Box::new(VarRailElm::new(x, y)),
            NewKind::Sweep => Box::new(SweepElm::new(x, y)),
            NewKind::Noise => Box::new(NoiseElm::new(x, y)),
            NewKind::Antenna => Box::new(AntennaElm::new(x, y)),
            NewKind::Ammeter => Box::new(AmmeterElm::new(x, y)),
            NewKind::OhmMeter => Box::new(OhmMeterElm::new(x, y)),
            NewKind::TestPoint => Box::new(TestPointElm::new(x, y)),
            NewKind::StopTrigger => Box::new(StopTriggerElm::new(x, y)),
            NewKind::DataRecorder => Box::new(DataRecorderElm::new(x, y)),
            NewKind::Fuse => Box::new(FuseElm::new(x, y)),
            NewKind::Lamp => Box::new(LampElm::new(x, y)),
            NewKind::Pot => Box::new(PotElm::new(x, y)),
            NewKind::SparkGap => Box::new(SparkGapElm::new(x, y)),
            NewKind::Memristor => Box::new(MemristorElm::new(x, y)),
            NewKind::Thermistor => Box::new(ThermistorNTCElm::new(x, y)),
            NewKind::Ldr => Box::new(LDRElm::new(x, y)),
            NewKind::Crystal => Box::new(CrystalElm::new(x, y)),
            NewKind::TransLine => Box::new(TransLineElm::new(x, y)),
            NewKind::MbbSwitch => Box::new(MBBSwitchElm::new(x, y)),
            NewKind::AnalogSwitch => Box::new(AnalogSwitchElm::new(x, y)),
            NewKind::AnalogSwitch2 => Box::new(AnalogSwitch2Elm::new(x, y)),
            NewKind::NJfet => Box::new(JfetElm::new(x, y, false)),
            NewKind::PJfet => Box::new(JfetElm::new(x, y, true)),
            NewKind::Scr => Box::new(SCRElm::new(x, y)),
            NewKind::Triac => Box::new(TriacElm::new(x, y)),
            NewKind::Diac => Box::new(DiacElm::new(x, y)),
            NewKind::TunnelDiode => Box::new(TunnelDiodeElm::new(x, y)),
            NewKind::Varactor => Box::new(VaractorElm::new(x, y, &mut self.sim.models)),
            NewKind::NpnDarlington => {
                Box::new(DarlingtonElm::new(x, y, false, &mut self.sim.models))
            }
            NewKind::PnpDarlington => {
                Box::new(DarlingtonElm::new(x, y, true, &mut self.sim.models))
            }
            NewKind::Triode => Box::new(TriodeElm::new(x, y)),
            NewKind::Transformer => Box::new(TransformerElm::new(x, y)),
            NewKind::TappedTransformer => Box::new(TappedTransformerElm::new(x, y)),
            NewKind::CustomTransformer => Box::new(CustomTransformerElm::new(x, y)),
            NewKind::Relay => Box::new(RelayElm::new(x, y)),
            NewKind::TimeDelayRelay => Box::new(TimeDelayRelayElm::new(x, y)),
            NewKind::DcMotor => Box::new(DcMotorElm::new(x, y)),
            NewKind::Optocoupler => Box::new(OptocouplerElm::new(x, y, &mut self.sim.models)),
            NewKind::LedArray => Box::new(LedArrayElm::new(x, y, &mut self.sim.models)),
            NewKind::OpAmpReal => Box::new(OpAmpRealElm::new(x, y)),
            NewKind::Comparator => Box::new(ComparatorElm::new(x, y)),
            NewKind::Ota => Box::new(OTAElm::new(x, y)),
            NewKind::Cc2 => Box::new(CC2Elm::new(x, y)),
            NewKind::Cc2Neg => Box::new(CC2NegElm::new(x, y)),
            NewKind::Vcvs => Box::new(VCVSElm::new(x, y)),
            NewKind::Vccs => Box::new(VCCSElm::new(x, y)),
            NewKind::Ccvs => Box::new(CCVSElm::new(x, y)),
            NewKind::Cccs => Box::new(CCCSElm::new(x, y)),
            NewKind::Schmitt => Box::new(SchmittElm::new(x, y)),
            NewKind::InvertingSchmitt => Box::new(InvertingSchmittElm::new(x, y)),
            NewKind::Monostable => Box::new(MonostableElm::new(x, y)),
            NewKind::Vco => Box::new(VCOElm::new(x, y)),
            NewKind::PhaseComp => Box::new(PhaseCompElm::new(x, y)),
            NewKind::Timer => Box::new(TimerElm::new(x, y)),
            NewKind::Am => Box::new(AMElm::new(x, y)),
            NewKind::Fm => Box::new(FMElm::new(x, y)),
            NewKind::DFlipFlop => Box::new(DFlipFlopElm::new(x, y)),
            NewKind::JkFlipFlop => Box::new(JKFlipFlopElm::new(x, y)),
            NewKind::TFlipFlop => Box::new(TFlipFlopElm::new(x, y)),
            NewKind::Latch => Box::new(LatchElm::new(x, y)),
            NewKind::Counter => Box::new(CounterElm::new(x, y)),
            NewKind::RingCounter => Box::new(RingCounterElm::new(x, y)),
            NewKind::SevenSeg => Box::new(SevenSegElm::new(x, y)),
            NewKind::SevenSegDecoder => Box::new(SevenSegDecoderElm::new(x, y)),
            NewKind::Mux => Box::new(MultiplexerElm::new(x, y)),
            NewKind::Demux => Box::new(DeMultiplexerElm::new(x, y)),
            NewKind::PisoShift => Box::new(PisoShiftElm::new(x, y)),
            NewKind::SipoShift => Box::new(SipoShiftElm::new(x, y)),
            NewKind::SeqGen => Box::new(SeqGenElm::new(x, y)),
            NewKind::HalfAdder => Box::new(HalfAdderElm::new(x, y)),
            NewKind::FullAdder => Box::new(FullAdderElm::new(x, y)),
            NewKind::TriState => Box::new(TriStateElm::new(x, y)),
            NewKind::Sram => Box::new(SRAMElm::new(x, y)),
            NewKind::Adc => Box::new(ADCElm::new(x, y)),
            NewKind::Dac => Box::new(DACRealElm::new(x, y)),
            NewKind::Inverter => Box::new(InverterElm::new(x, y)),
            NewKind::LogicInput => Box::new(LogicInputElm::new(x, y)),
            NewKind::LogicOutput => Box::new(LogicOutputElm::new(x, y)),
            NewKind::LabeledNode => Box::new(LabeledNodeElm::new(x, y)),
            NewKind::Text => Box::new(TextElm::new(x, y)),
            NewKind::Box => Box::new(BoxElm::new(x, y)),
            NewKind::ScopeElm => Box::new(ScopeElmElm::new(x, y)),
            NewKind::CustomLogic => Box::new(CustomLogicElm::new(x, y)),
            NewKind::CustomComposite => Box::new(CustomCompositeElm::new(x, y)),
            NewKind::AudioInput => Box::new(AudioInputElm::new(x, y)),
            NewKind::AudioOutput => Box::new(AudioOutputElm::new(x, y)),
        }
    }

    pub fn do_delete(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let mut sel = self.selection.clone();
        sel.sort_unstable();
        sel.dedup();
        for &i in sel.iter().rev() {
            if i < self.sim.elms.len() {
                self.sim.elms.remove(i);
            }
        }
        self.selection.clear();
        self.scopes.clear();
        self.sim.need_analyze = true;
    }

    pub fn select_all(&mut self) {
        self.selection = (0..self.sim.elms.len()).collect();
    }

    pub fn dump_selection(&mut self) -> String {
        if self.selection.is_empty() {
            return String::new();
        }
        self.sim.models.clear_dumped_flags();
        let o = self.sim.options();
        let mut f = 0;
        if o.dots {
            f |= 1;
        }
        if o.small_grid {
            f |= 2;
        }
        if !o.show_volts {
            f |= 4;
        }
        if o.show_power {
            f |= 8;
        }
        if !o.show_values {
            f |= 16;
        }
        if o.adjust_time_step {
            f |= 64;
        }
        let mut s = format!(
            "$ {} {} {} {} {} {} {}\n",
            f,
            fmt_f64(o.max_time_step),
            o.iter_count,
            o.current_bar,
            fmt_f64(o.voltage_range),
            o.power_bar,
            fmt_f64(o.min_time_step)
        );
        let mut sel = self.selection.clone();
        sel.sort_unstable();
        sel.dedup();
        for &i in &sel {
            if i < self.sim.elms.len() {
                if let Some(m) = self.sim.elms[i].dump_model(&mut self.sim.models) {
                    if !m.is_empty() {
                        s.push_str(&m);
                        s.push('\n');
                    }
                }
            }
        }
        for &i in &sel {
            if i < self.sim.elms.len() {
                s.push_str(&dump_elm(self.sim.elms[i].as_ref()));
                s.push('\n');
            }
        }
        s
    }

    pub fn do_paste(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        match read_circuit(text) {
            Ok(lc) => {
                self.push_undo();
                self.sim.models.merge_from(&lc.models);
                let n0 = self.sim.elms.len();
                let mut elms = lc.elms;
                for e in elms.iter_mut() {
                    e.move_by(32, 32);
                }
                self.sim.elms.extend(elms);
                self.selection = (n0..self.sim.elms.len()).collect();
                self.sim.need_analyze = true;
                self.status = format!("pasted {} elements", self.sim.elms.len() - n0);
            }
            Err(e) => self.status = format!("paste error: {e}"),
        }
    }

    pub fn add_scope(&mut self, elm: usize) {
        if elm < self.sim.elms.len() && self.sim.elms[elm].can_view_in_scope() {
            self.scopes.push(Scope::new(elm));
        }
    }

    // ---- hit testing ----
    fn elm_at(&self, wx: f64, wy: f64) -> Option<usize> {
        let (x, y) = (wx as i32, wy as i32);
        for (i, e) in self.sim.elms.iter().enumerate().rev() {
            let bb = &e.base().bounding_box;
            let pad = 3;
            if x >= bb.x - pad
                && x <= bb.x + bb.w + pad
                && y >= bb.y - pad
                && y <= bb.y + bb.h + pad
            {
                return Some(i);
            }
        }
        None
    }

    fn post_at(&self, sx: f32, sy: f32) -> Option<(usize, usize)> {
        let tol = 7.0;
        for (i, e) in self.sim.elms.iter().enumerate() {
            for p in 0..e.post_count() {
                let pt = e.get_post(p);
                let (px, py) = self.to_screen(pt.x as f64, pt.y as f64);
                if (px - sx).hypot(py - sy) <= tol {
                    return Some((i, p));
                }
            }
        }
        None
    }

    fn toggle_switch(elm: &mut Box<dyn CircuitElm>) -> bool {
        if let Some(s) = elm.as_any_mut().downcast_mut::<SwitchElm>() {
            s.toggle();
            return true;
        }
        if let Some(s) = elm.as_any_mut().downcast_mut::<Switch2Elm>() {
            s.toggle();
            return true;
        }
        if let Some(s) = elm.as_any_mut().downcast_mut::<PushSwitchElm>() {
            s.toggle();
            return true;
        }
        if let Some(s) = elm.as_any_mut().downcast_mut::<LogicInputElm>() {
            s.toggle();
            return true;
        }
        false
    }
}

fn find_default(nodes: &[ExampleNode]) -> Option<String> {
    for n in nodes {
        match n {
            ExampleNode::Circuit {
                file, highlight, ..
            } => {
                if *highlight {
                    return Some(file.clone());
                }
            }
            ExampleNode::Folder { children, .. } => {
                if let Some(f) = find_default(children) {
                    return Some(f);
                }
            }
        }
    }
    None
}

impl eframe::App for CircuitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
    }
}

impl CircuitApp {
    // one UI + simulation frame; callable headlessly from tests
    pub fn frame(&mut self, ctx: &egui::Context) {
        // load circuit texts picked via the browser file dialog (wasm only;
        // the queue is always empty natively)
        #[cfg(target_arch = "wasm32")]
        crate::text_dialogs::pump_pending_imports(self);
        self.sync_scope_lines();
        // ---- simulation step ----
        let now_ms = (ctx.input(|i| i.time) * 1000.0) as u64;
        let mut did = false;
        if self.sim.need_analyze {
            self.sim.analyze();
            self.sim.need_analyze = false;
            did = true;
        }
        if self.sim.sim_running {
            // Java runCircuit: scopes[i].timeStep() after each iteration
            self.sim
                .run_circuit_cb(did, now_ms, &mut |sim| {
                    for s in &mut self.scopes {
                        s.time_step(sim);
                    }
                });
        }
        // Java update(): lastFrameTime = lastTime at the end of the frame;
        // runCircuit uses it as the 500ms safety break
        self.sim.last_frame_time = now_ms;
        let delta_ms = if self.last_wall_ms == 0 {
            16
        } else {
            (now_ms.saturating_sub(self.last_wall_ms)).min(1000)
        };
        self.last_wall_ms = now_ms;

        // ---- menus / run controls / scopes panel ----
        menus::top_bar(ctx, self);
        menus::control_panel(ctx, self);
        self.scope_panel(ctx);

        // ---- canvas ----
        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.max_rect();
            let painter = ui.painter().clone();
            painter.rect_filled(rect, 0.0, if self.printable { Color32::WHITE } else { Color32::BLACK });

            let (ptr_pos, primary_pressed, primary_released, middle_down, space_down, scroll_y) =
                ctx.input(|i| {
                    (
                        i.pointer.hover_pos(),
                        i.pointer.button_pressed(egui::PointerButton::Primary),
                        i.pointer.button_released(egui::PointerButton::Primary),
                        i.pointer.button_down(egui::PointerButton::Middle),
                        i.key_down(egui::Key::Space),
                        i.smooth_scroll_delta.y,
                    )
                });
            let hovered = ptr_pos.map_or(false, |p| rect.contains(p));

            // zoom with wheel
            if hovered && scroll_y.abs() > f32::EPSILON {
                if let Some(p) = ptr_pos {
                    let (wx, wy) = self.to_world(p.x, p.y);
                    let new_zoom = (self.zoom * (scroll_y as f64 * 0.0015).exp()).clamp(0.25, 4.0);
                    self.pan[0] = p.x as f64 - wx * new_zoom;
                    self.pan[1] = p.y as f64 - wy * new_zoom;
                    self.zoom = new_zoom;
                }
            }

            // pan with middle button or space+left
            match &mut self.drag {
                Some(Drag::Pan { start, pan0 }) => {
                    if !middle_down && !space_down {
                        self.drag = None;
                    } else if let Some(p) = ptr_pos {
                        self.pan[0] = pan0[0] + (p.x - start.x) as f64;
                        self.pan[1] = pan0[1] + (p.y - start.y) as f64;
                    }
                }
                _ => {
                    if hovered && (middle_down || (space_down && primary_pressed)) {
                        if let Some(p) = ptr_pos {
                            self.drag = Some(Drag::Pan {
                                start: p,
                                pan0: self.pan,
                            });
                        }
                    }
                }
            }

            // ---- primary interactions ----
            if self.drag.is_none() && hovered && primary_pressed && !space_down {
                if let Some(p) = ptr_pos {
                    let (wx, wy) = self.to_world(p.x, p.y);
                    // Java onDoubleClick: open the element edit dialog. egui
                    // reports the double click on the *release* of the second
                    // click, so it is handled in the release path below.
                    if let Some(k) = self.pending_kind {
                        let (sx, sy) = self.snap_pt(wx, wy);
                        self.pending = Some(self.create_new(k, sx, sy));
                        self.drag = Some(Drag::PendingOut { start: (sx, sy) });
                    } else if let Some((ei, pi)) = self.post_at(p.x, p.y) {
                        let pt = self.sim.elms[ei].get_post(pi);
                        self.drag = Some(Drag::Post {
                            elm: ei,
                            post: pi,
                            last: (pt.x, pt.y),
                            snapshot: self.sim.dump(),
                            moved: false,
                        });
                    } else if let Some(ei) = self.elm_at(wx, wy) {
                        if !self.selection.contains(&ei) {
                            self.selection = vec![ei];
                        }
                        let (sx, sy) = self.snap_pt(wx, wy);
                        self.drag = Some(Drag::Elms {
                            start: (sx, sy),
                            applied: (0, 0),
                            snapshot: self.sim.dump(),
                            moved: false,
                        });
                    } else {
                        self.selection.clear();
                        self.drag = Some(Drag::Rect { start: p });
                    }
                }
            }

            // drag updates
            if let Some(p) = ptr_pos {
                let (wx, wy) = self.to_world(p.x, p.y);
                let snapped = self.snap_pt(wx, wy);
                let grid = self.grid();
                match &mut self.drag {
                    Some(Drag::Post { elm, post, last, moved, .. }) => {
                        let dx = snapped.0 - last.0;
                        let dy = snapped.1 - last.1;
                        if dx != 0 || dy != 0 {
                            self.sim.elms[*elm].move_point(*post, dx, dy);
                            *last = snapped;
                            *moved = true;
                            self.sim.need_analyze = true;
                        }
                    }
                    Some(Drag::Elms { start, applied, moved, .. }) => {
                        let tx = snapped.0 - start.0;
                        let ty = snapped.1 - start.1;
                        let dx = tx - applied.0;
                        let dy = ty - applied.1;
                        if dx != 0 || dy != 0 {
                            for &i in &self.selection {
                                if i < self.sim.elms.len() {
                                    self.sim.elms[i].move_by(dx, dy);
                                }
                            }
                            *applied = (tx, ty);
                            *moved = true;
                            self.sim.need_analyze = true;
                        }
                    }
                    Some(Drag::PendingOut { start }) => {
                        if let Some(pend) = &mut self.pending {
                            if snapped != *start {
                                pend.drag(snapped.0, snapped.1, &grid);
                            }
                        }
                    }
                    _ => {}
                }
            }

            // release
            if primary_released {
                let drag = self.drag.take();
                match drag {
                    Some(Drag::Post { snapshot, moved, .. }) => {
                        if moved {
                            self.undo.push(snapshot);
                        }
                    }
                    Some(Drag::Elms { snapshot, moved, .. }) => {
                        if moved {
                            self.undo.push(snapshot);
                        } else if let Some(&ei) = self.selection.first() {
                            // plain click: toggle switches; double-click opens
                            // the edit dialog (Java onDoubleClick -> doEdit,
                            // which skips SwitchElm subclasses)
                            if ei < self.sim.elms.len() {
                                let k = self.sim.elms[ei].kind();
                                if matches!(
                                    k,
                                    ElmKind::Switch
                                        | ElmKind::Switch2
                                        | ElmKind::PushSwitch
                                        | ElmKind::MbbSwitch
                                        | ElmKind::LogicInput
                                ) {
                                    self.push_undo();
                                    if Self::toggle_switch(&mut self.sim.elms[ei]) {
                                        self.sim.need_analyze = true;
                                    }
                                } else if ctx.input(|i| {
                                    i.pointer
                                        .button_double_clicked(egui::PointerButton::Primary)
                                }) {
                                    self.edit = Some(edit_dialog::open(&self.sim, ei));
                                }
                            }
                        }
                    }
                    Some(Drag::Rect { start }) => {
                        if let Some(p) = ptr_pos {
                            let (wx1, wy1) = self.to_world(start.x.min(p.x), start.y.min(p.y));
                            let (wx2, wy2) = self.to_world(start.x.max(p.x), start.y.max(p.y));
                            if (wx2 - wx1).abs() > 4.0 || (wy2 - wy1).abs() > 4.0 {
                                self.selection.clear();
                                for (i, e) in self.sim.elms.iter().enumerate() {
                                    let bb = &e.base().bounding_box;
                                    if (bb.x as f64) < wx2
                                        && (bb.x + bb.w) as f64 > wx1
                                        && (bb.y as f64) < wy2
                                        && (bb.y + bb.h) as f64 > wy1
                                    {
                                        self.selection.push(i);
                                    }
                                }
                            }
                        }
                    }
                    Some(Drag::PendingOut { .. }) => {
                        if let Some(pend) = self.pending.take() {
                            let b = pend.base();
                            if b.x != b.x2 || b.y != b.y2 {
                                self.push_undo();
                                self.sim.elms.push(pend);
                                self.sim.need_analyze = true;
                            }
                        }
                    }
                    _ => {}
                }
            }

            // right click: context menu
            if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary)) {
                if let Some(p) = ptr_pos {
                    let (wx, wy) = self.to_world(p.x, p.y);
                    if let Some(ei) = self.elm_at(wx, wy) {
                        self.context_menu = Some((ei, p));
                    }
                }
            }

            // ---- keyboard ----
            self.handle_keys(ctx);

            // ---- draw ----
            self.draw_canvas(&painter, ptr_pos, delta_ms as f64);
        });

        // ---- edit dialog ----
        if let Some(mut es) = self.edit.take() {
            let keep = edit_dialog::show(ctx, &mut es, &mut self.sim);
            if keep {
                self.edit = Some(es);
            } else {
                self.sim.need_analyze = true;
            }
        }

        // ---- scope properties dialogs (Java ScopePropertiesDialog) ----
        for s in &mut self.scopes {
            if s.settings_open {
                s.settings_window(ctx, &self.sim, &self.locale);
            }
        }

        // ---- text import/export dialogs ----
        crate::text_dialogs::show(ctx, self);

        // context menu popup
        if let Some((ei, pos)) = self.context_menu {
            let mut action_done = false;
            let resp = egui::Area::new(egui::Id::new("ctx_menu"))
                .fixed_pos(pos)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    ui.set_min_width(140.0);
                    ui.label(format!("{:?}", self.sim.elms[ei].kind()));
                    ui.separator();
                    if ui.button(self.locale.tr("Edit...")).clicked() {
                        self.edit = Some(edit_dialog::open(&self.sim, ei));
                        action_done = true;
                    }
                    if ui.button(self.locale.tr("View in Scope")).clicked() {
                        self.add_scope(ei);
                        action_done = true;
                    }
                    if ui.button(self.locale.tr("Delete")).clicked() {
                        self.selection = vec![ei];
                        self.do_delete();
                        action_done = true;
                    }
                })
                .response;
            let released_outside = ctx.input(|i| {
                i.pointer.button_released(egui::PointerButton::Primary)
                    && i.pointer
                        .hover_pos()
                        .map_or(false, |p| !resp.rect.contains(p))
            });
            if action_done || released_outside {
                self.context_menu = None;
            }
        }

        // status bar
        let status = if let Some(msg) = &self.sim.cx.stop_message {
            format!("{} {}", self.locale.tr("STOPPED:"), msg)
        } else {
            let info = if self.selection.len() == 1 {
                let mut v = Vec::new();
                self.sim.elms[self.selection[0]].get_info(&mut v);
                v.join("  ")
            } else {
                String::new()
            };
            format!(
                "t = {:.6}s  dt = {:.2e}  {}",
                self.sim.cx.t, self.sim.cx.time_step, info
            )
        };
        self.status = status;
        egui::TopBottomPanel::bottom("status").exact_height(20.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                if let Some(k) = self.pending_kind {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!(
                            "{} {} {}",
                            self.locale.tr("adding:"),
                            self.locale.tr(k.label()),
                            self.locale.tr("(Esc to cancel)")
                        ));
                    });
                }
            });
        });

        ctx.request_repaint();
    }
}

impl CircuitApp {
    fn handle_keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (events, cmd) = ctx.input(|i| (i.events.clone(), i.modifiers.command));
        for e in &events {
            match e {
                egui::Event::Paste(text) => self.do_paste(text),
                egui::Event::Key {
                    key, pressed: true, ..
                } => {
                    use egui::Key::*;
                    match key {
                        Z if cmd => self.do_undo(),
                        Y if cmd => self.do_redo(),
                        C if cmd => {
                            let s = self.dump_selection();
                            if !s.is_empty() {
                                ctx.copy_text(s);
                            }
                        }
                        X if cmd => {
                            let s = self.dump_selection();
                            if !s.is_empty() {
                                ctx.copy_text(s);
                                self.do_delete();
                            }
                        }
                        A if cmd => self.select_all(),
                        Delete | Backspace => self.do_delete(),
                        Escape => {
                            self.pending_kind = None;
                            self.pending = None;
                            self.selection.clear();
                        }
                        Enter => {
                            if self.selection.len() == 1 {
                                let ei = self.selection[0];
                                if ei < self.sim.elms.len() {
                                    let k = self.sim.elms[ei].kind();
                                    if matches!(
                                        k,
                                        ElmKind::Switch | ElmKind::Switch2 | ElmKind::PushSwitch | ElmKind::LogicInput
                                    ) {
                                        self.push_undo();
                                        if Self::toggle_switch(&mut self.sim.elms[ei]) {
                                            self.sim.need_analyze = true;
                                        }
                                    } else {
                                        self.edit = Some(edit_dialog::open(&self.sim, ei));
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    fn scope_panel(&mut self, ctx: &egui::Context) {
        if self.scopes.is_empty() {
            return;
        }
        egui::TopBottomPanel::bottom("scopes")
            .exact_height(170.0)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let n = self.scopes.len().max(1) as f32;
                let w = rect.width() / n;
                let mut remove = None;
                for (i, s) in self.scopes.iter_mut().enumerate() {
                    let r = Rect::from_min_size(
                        Pos2::new(rect.min.x + w * i as f32, rect.min.y),
                        Vec2::new(w - 2.0, rect.height()),
                    );
                    s.draw(ui, &self.sim, r);
                    if let Some(crate::scopes::ScopeCmd::Remove) = s.header_buttons(ui, r) {
                        remove = Some(i);
                    }
                }
                if let Some(i) = remove {
                    self.scopes.remove(i);
                }
            });
    }

    fn draw_canvas(&mut self, painter: &egui::Painter, ptr_pos: Option<Pos2>, delta_ms: f64) {
        let mut backend = EguiBackend::new(painter, self.zoom, self.pan[0], self.pan[1]);

        // grid dots
        let gs = self.sim.grid_size() as f64;
        if self.zoom * gs >= 5.0 {
            let full = painter.clip_rect();
            let (wx0, wy0) = self.to_world(full.min.x, full.min.y);
            let (wx1, wy1) = self.to_world(full.max.x, full.max.y);
            let dot = if self.printable { Color32::LIGHT_GRAY } else { Color32::from_gray(50) };
            let mut ix = (wx0 / gs).floor() as i32;
            while (ix as f64) * gs <= wx1 {
                let mut iy = (wy0 / gs).floor() as i32;
                while (iy as f64) * gs <= wy1 {
                    let (sx, sy) = self.to_screen(ix as f64 * gs, iy as f64 * gs);
                    painter.circle_filled(Pos2::new(sx, sy), 1.0, dot);
                    iy += 1;
                }
                ix += 1;
            }
        }

        // mark selection flags
        for (i, e) in self.sim.elms.iter_mut().enumerate() {
            e.base_mut().selected = self.selection.contains(&i);
        }

        let current_mult =
            1.7 * delta_ms * (self.sim.current_bar as f64 / 3.5 - 14.2).exp();
        let current_mult = if !self.convention { -current_mult } else { current_mult };
        let power_mult = (self.sim.power_bar as f64 / 4.762 - 7.0).exp();

        let mut g = DrawCtx::new(&mut backend);
        g.sim_running = self.sim.sim_running && !self.sim.cx.stopped();
        g.show_volts = self.sim.show_volts;
        g.show_power = self.sim.show_power;
        g.show_dots = self.sim.show_dots;
        g.show_values = self.sim.show_values;
        g.convention = self.convention;
        g.euro_resistor = self.euro_resistor;
        g.euro_gate = self.euro_gate;
        g.printable = self.printable;
        g.drag_elm_active = self.pending.is_some();
        g.voltage_range = self.sim.voltage_range;
        g.current_mult = current_mult;
        g.power_mult = power_mult;
        g.build_color_scale(Color::RED, Color::CYAN, Color::LIGHT_GRAY);

        for i in 0..self.sim.elms.len() {
            self.sim.elms[i].draw(&mut g);
            self.sim.elms[i].draw_posts(&mut g);
        }
        if let Some(pend) = &mut self.pending {
            pend.draw(&mut g);
        }
        drop(g);

        // selection rectangles
        for &i in &self.selection {
            if i < self.sim.elms.len() {
                let bb = &self.sim.elms[i].base().bounding_box;
                let (x1, y1) = self.to_screen((bb.x - 3) as f64, (bb.y - 3) as f64);
                let (x2, y2) = self.to_screen((bb.x + bb.w + 3) as f64, (bb.y + bb.h + 3) as f64);
                painter.rect_stroke(
                    Rect::from_min_max(Pos2::new(x1, y1), Pos2::new(x2, y2)),
                    0.0,
                    egui::Stroke::new(1.0_f32, Color32::WHITE),
                    egui::StrokeKind::Middle,
                );
            }
        }

        // drag-select rectangle
        if let Some(Drag::Rect { start }) = &self.drag {
            if let Some(p) = ptr_pos {
                painter.rect_stroke(
                    Rect::from_min_max(*start, p),
                    0.0,
                    egui::Stroke::new(1.0_f32, Color32::GRAY),
                    egui::StrokeKind::Middle,
                );
            }
        }
    }
}
