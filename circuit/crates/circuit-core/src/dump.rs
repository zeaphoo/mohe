//! Circuit file format: read/dump. Port of CirSim.readCircuit/dumpCircuit,
//! readOptions, createCe, plus CustomLogicModel escape/unescape.

use crate::elm::adder::{FullAdderElm, HalfAdderElm};
use crate::elm::adc::ADCElm;
use crate::elm::am::AMElm;
use crate::elm::ammeter::AmmeterElm;
use crate::elm::analogswitch::{AnalogSwitch2Elm, AnalogSwitchElm};
use crate::elm::antenna::AntennaElm;
use crate::elm::audio::{AudioInputElm, AudioOutputElm};
use crate::elm::box_elm::BoxElm;
use crate::elm::capacitor::{CapacitorElm, PolarCapacitorElm};
use crate::elm::cc2::CC2Elm;
use crate::elm::comparator::ComparatorElm;
use crate::elm::composite::{CustomCompositeElm, CustomCompositeModel};
use crate::elm::controlled::{CCCSElm, CCVSElm, VCCSElm, VCVSElm};
use crate::elm::counter::CounterElm;
use crate::elm::crystal::CrystalElm;
use crate::elm::current::CurrentElm;
use crate::elm::customlogic::{CustomLogicElm, CustomLogicModel};
use crate::elm::dac::DACRealElm;
use crate::elm::darlington::DarlingtonElm;
use crate::elm::datarecorder::DataRecorderElm;
use crate::elm::dcmotor::DcMotorElm;
use crate::elm::diac::DiacElm;
use crate::elm::dflipflop::DFlipFlopElm;
use crate::elm::diode::{DiodeElm, LedElm, ZenerElm};
use crate::elm::fm::FMElm;
use crate::elm::fuse::FuseElm;
use crate::elm::gate::{GateElm, GateKind};
use crate::elm::ground::GroundElm;
use crate::elm::inductor::InductorElm;
use crate::elm::inverter::InverterElm;
use crate::elm::jfet::JfetElm;
use crate::elm::jkflipflop::JKFlipFlopElm;
use crate::elm::labelednode::LabeledNodeElm;
use crate::elm::lamp::LampElm;
use crate::elm::latch::LatchElm;
use crate::elm::ldr::LDRElm;
use crate::elm::ledarray::LedArrayElm;
use crate::elm::logicinput::LogicInputElm;
use crate::elm::logicoutput::LogicOutputElm;
use crate::elm::mbbswitch::MBBSwitchElm;
use crate::elm::memristor::MemristorElm;
use crate::elm::models::ModelRegistry;
use crate::elm::monostable::MonostableElm;
use crate::elm::mosfet::MosfetElm;
use crate::elm::mux::{DeMultiplexerElm, MultiplexerElm};
use crate::elm::noise::NoiseElm;
use crate::elm::ohmmeter::OhmMeterElm;
use crate::elm::opamp::OpAmpElm;
use crate::elm::opampreal::OpAmpRealElm;
use crate::elm::optocoupler::OptocouplerElm;
use crate::elm::ota::OTAElm;
use crate::elm::output::OutputElm;
use crate::elm::phasecomp::PhaseCompElm;
use crate::elm::pot::PotElm;
use crate::elm::probe::ProbeElm;
use crate::elm::rail::RailElm;
use crate::elm::raw::RawElm;
use crate::elm::relay::{RelayElm, TimeDelayRelayElm};
use crate::elm::resistor::ResistorElm;
use crate::elm::ringcounter::RingCounterElm;
use crate::elm::schmitt::{InvertingSchmittElm, SchmittElm};
use crate::elm::scope_elm::ScopeElmElm;
use crate::elm::scr::SCRElm;
use crate::elm::seqgen::SeqGenElm;
use crate::elm::sevenseg::SevenSegElm;
use crate::elm::sevensegdecoder::SevenSegDecoderElm;
use crate::elm::shift::{PisoShiftElm, SipoShiftElm};
use crate::elm::sparkgap::SparkGapElm;
use crate::elm::sram::SRAMElm;
use crate::elm::stoptrigger::StopTriggerElm;
use crate::elm::sweep::SweepElm;
use crate::elm::switch_elm::{Switch2Elm, SwitchElm};
use crate::elm::testpoint::TestPointElm;
use crate::elm::text_elm::TextElm;
use crate::elm::tflipflop::TFlipFlopElm;
use crate::elm::thermistor::ThermistorNTCElm;
use crate::elm::timer::TimerElm;
use crate::elm::transline::TransLineElm;
use crate::elm::transformer::{CustomTransformerElm, TappedTransformerElm, TransformerElm};
use crate::elm::transistor::TransistorElm;
use crate::elm::triac::TriacElm;
use crate::elm::triode::TriodeElm;
use crate::elm::tristrate::TriStateElm;
use crate::elm::tunnel_diode::TunnelDiodeElm;
use crate::elm::varactor::VaractorElm;
use crate::elm::varrail::VarRailElm;
use crate::elm::vco::VCOElm;
use crate::elm::voltage::VoltageElm;
use crate::elm::wire::WireElm;
use crate::elm::CircuitElm;

// Java StringTokenizer(line, " +\t\n\r\f")
const DELIMS: &str = " +\t\n\r\u{000C}";

fn is_delim(c: char) -> bool {
    DELIMS.contains(c)
}

pub struct Toks<'a> {
    rest: &'a str,
}

impl<'a> Toks<'a> {
    pub fn new(s: &'a str) -> Self {
        Toks { rest: s }
    }

    pub fn next_str(&mut self) -> Option<&'a str> {
        let s = self.rest.trim_start_matches(is_delim);
        if s.is_empty() {
            self.rest = s;
            return None;
        }
        let end = s.find(is_delim).unwrap_or(s.len());
        self.rest = &s[end..];
        Some(&s[..end])
    }

    pub fn has_more(&mut self) -> bool {
        !self.rest.trim_start_matches(is_delim).is_empty()
    }

    pub fn next_i32(&mut self) -> Option<i32> {
        self.next_str()?.parse().ok()
    }

    pub fn next_f64(&mut self) -> Option<f64> {
        self.next_str()?.parse().ok()
    }

    // remaining tokens joined with spaces (RawElm passthrough)
    pub fn rest_joined(&mut self) -> String {
        let mut out = String::new();
        while let Some(t) = self.next_str() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(t);
        }
        out
    }
}

// CustomLogicModel.escape
pub fn escape(s: &str) -> String {
    if s.is_empty() {
        return "\\0".to_string();
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            ' ' => out.push_str("\\s"),
            '+' => out.push_str("\\p"),
            '=' => out.push_str("\\q"),
            '#' => out.push_str("\\h"),
            '&' => out.push_str("\\a"),
            c => out.push(c),
        }
    }
    out
}

// CustomLogicModel.unescape
pub fn unescape(s: &str) -> String {
    if s == "\\0" {
        return String::new();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            match chars[i + 1] {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                's' => out.push(' '),
                'p' => out.push('+'),
                'q' => out.push('='),
                'h' => out.push('#'),
                'a' => out.push('&'),
                c => out.push(c),
            }
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

// Format an f64 like Java's Double.toString (close enough for round-trip):
// scientific for |v| < 1e-3 or |v| >= 1e7, always with a decimal point.
pub fn fmt_f64(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let a = v.abs();
    if a != 0.0 && (a < 1e-3 || a >= 1e7) {
        let s = format!("{:e}", v); // e.g. "5e-6", "1.234e-9"
        let (mant, exp) = s.split_once('e').unwrap();
        let mant = if mant.contains('.') {
            mant.to_string()
        } else {
            format!("{}.0", mant)
        };
        format!("{}E{}", mant, exp)
    } else {
        let s = format!("{}", v);
        if s.contains('.') || s.contains('e') || s.contains('E') {
            s
        } else {
            format!("{}.0", s)
        }
    }
}

// contents of the "$" options line
#[derive(Clone, Debug)]
pub struct Options {
    pub dots: bool,
    pub small_grid: bool,
    pub show_volts: bool,
    pub show_power: bool,
    pub show_values: bool,
    pub adjust_time_step: bool,
    pub max_time_step: f64,
    pub min_time_step: f64,
    pub iter_count: i32, // speedBar value
    pub current_bar: i32,
    pub power_bar: i32,
    pub voltage_range: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            dots: false,
            small_grid: false,
            show_volts: true,
            show_power: false,
            show_values: true,
            adjust_time_step: false,
            max_time_step: 5e-6,
            min_time_step: 50e-12,
            iter_count: 117,
            current_bar: 50,
            power_bar: 50,
            voltage_range: 5.0,
        }
    }
}

// Java CirSim.getIterCount()
pub fn iter_count_to_f64(speed_bar: i32) -> f64 {
    if speed_bar == 0 {
        0.0
    } else {
        0.1 * ((speed_bar - 61) as f64 / 24.0).exp()
    }
}

// port of readOptions
pub fn read_options(toks: &mut Toks) -> Option<Options> {
    let flags = toks.next_i32()?;
    let mut o = Options::default();
    o.dots = flags & 1 != 0;
    o.small_grid = flags & 2 != 0;
    o.show_volts = flags & 4 == 0;
    o.show_power = flags & 8 == 8;
    o.show_values = flags & 16 == 0;
    o.adjust_time_step = flags & 64 != 0;
    o.max_time_step = toks.next_f64()?;
    // Java stores iterCount = 0.1*exp((speed-61)/24) in the dump; convert back
    let sp = toks.next_f64()?;
    o.iter_count = ((10.0 * sp).ln() * 24.0 + 61.5) as i32;
    o.current_bar = toks.next_i32()?;
    o.voltage_range = toks.next_f64()?;
    // optional trailing fields
    if let Some(pb) = toks.next_i32() {
        o.power_bar = pb;
    }
    if let Some(mt) = toks.next_f64() {
        o.min_time_step = mt;
    }
    Some(o)
}

pub struct LoadedCircuit {
    pub options: Options,
    pub elms: Vec<Box<dyn CircuitElm>>,
    pub models: ModelRegistry,
    pub scope_lines: Vec<String>,          // 'o' lines, verbatim
    pub custom_logic_lines: Vec<String>,   // '!' lines, verbatim
    pub custom_composite_lines: Vec<String>, // '.' lines, verbatim
    pub adjustable_lines: Vec<String>,     // '38' lines, without the "38" prefix
    pub hint: Option<(i32, i32, i32)>,
}

// port of CirSim.createCe. Unimplemented types become RawElm so files
// round-trip completely.
pub fn create_from_dump(
    tint: u32,
    x: i32,
    y: i32,
    x2: i32,
    y2: i32,
    f: u32,
    toks: &mut Toks,
    models: &mut ModelRegistry,
    cl_models: &[CustomLogicModel],
    cc_models: &[CustomCompositeModel],
) -> Option<Box<dyn CircuitElm>> {
    match tint {
        0x77 /* 'w' */ => Some(Box::new(WireElm::from_dump(x, y, x2, y2, f))),
        0x67 /* 'g' */ => Some(Box::new(GroundElm::from_dump(x, y, x2, y2, f, toks))),
        0x72 /* 'r' */ => Some(Box::new(ResistorElm::from_dump(x, y, x2, y2, f, toks))),
        0x76 /* 'v' */ => Some(Box::new(VoltageElm::from_dump(x, y, x2, y2, f, toks))),
        0x69 /* 'i' */ => Some(Box::new(CurrentElm::from_dump(x, y, x2, y2, f, toks))),
        0x73 /* 's' */ => Some(Box::new(SwitchElm::from_dump(x, y, x2, y2, f, toks))),
        0x53 /* 'S' */ => Some(Box::new(Switch2Elm::from_dump(x, y, x2, y2, f, toks))),
        0x63 /* 'c' */ => Some(Box::new(CapacitorElm::from_dump(x, y, x2, y2, f, toks))),
        209 => Some(Box::new(PolarCapacitorElm::from_dump(x, y, x2, y2, f, toks))),
        0x6c /* 'l' */ => Some(Box::new(InductorElm::from_dump(x, y, x2, y2, f, toks))),
        0x64 /* 'd' */ => Some(Box::new(DiodeElm::from_dump(x, y, x2, y2, f, toks, models))),
        162 => Some(Box::new(LedElm::from_dump(x, y, x2, y2, f, toks, models))),
        0x7a /* 'z' */ => Some(Box::new(ZenerElm::from_dump(x, y, x2, y2, f, toks, models))),
        0x74 /* 't' */ => {
            Some(Box::new(TransistorElm::from_dump(x, y, x2, y2, f, toks, models)))
        }
        0x66 /* 'f' */ => Some(Box::new(MosfetElm::from_dump(x, y, x2, y2, f, toks))),
        0x61 /* 'a' */ => Some(Box::new(OpAmpElm::from_dump(x, y, x2, y2, f, toks))),
        150 => Some(Box::new(GateElm::from_dump(GateKind::And, x, y, x2, y2, f, toks))),
        151 => Some(Box::new(GateElm::from_dump(GateKind::Nand, x, y, x2, y2, f, toks))),
        152 => Some(Box::new(GateElm::from_dump(GateKind::Or, x, y, x2, y2, f, toks))),
        153 => Some(Box::new(GateElm::from_dump(GateKind::Nor, x, y, x2, y2, f, toks))),
        154 => Some(Box::new(GateElm::from_dump(GateKind::Xor, x, y, x2, y2, f, toks))),
        0x70 /* 'p' */ => Some(Box::new(ProbeElm::from_dump(x, y, x2, y2, f, toks))),
        0x4f /* 'O' */ => Some(Box::new(OutputElm::from_dump(x, y, x2, y2, f, toks))),
        // ---- P2/P3/P4 element types ----
        0x52 /* 'R' */ => Some(Box::new(RailElm::from_dump(x, y, x2, y2, f, toks))),
        0x41 /* 'A' */ => Some(Box::new(AntennaElm::from_dump(x, y, x2, y2, f, toks))),
        0x49 /* 'I' */ => Some(Box::new(InverterElm::from_dump(x, y, x2, y2, f, toks))),
        0x4c /* 'L' */ => Some(Box::new(LogicInputElm::from_dump(x, y, x2, y2, f, toks))),
        0x4d /* 'M' */ => Some(Box::new(LogicOutputElm::from_dump(x, y, x2, y2, f, toks))),
        0x62 /* 'b' */ => Some(Box::new(BoxElm::from_dump(x, y, x2, y2, f, toks))),
        0x78 /* 'x' */ => Some(Box::new(TextElm::from_dump(x, y, x2, y2, f, toks))),
        0x6a /* 'j' */ => Some(Box::new(JfetElm::from_dump(x, y, x2, y2, f, toks))),
        0x6d /* 'm' */ => Some(Box::new(MemristorElm::from_dump(x, y, x2, y2, f, toks))),
        0x6e /* 'n' */ => Some(Box::new(NoiseElm::from_dump(x, y, x2, y2, f, toks))),
        0x54 /* 'T' */ => Some(Box::new(TransformerElm::from_dump(x, y, x2, y2, f, toks))),
        155 => Some(Box::new(DFlipFlopElm::from_dump(x, y, x2, y2, f, toks))),
        156 => Some(Box::new(JKFlipFlopElm::from_dump(x, y, x2, y2, f, toks))),
        157 => Some(Box::new(SevenSegElm::from_dump(x, y, x2, y2, f, toks))),
        158 => Some(Box::new(VCOElm::from_dump(x, y, x2, y2, f, toks))),
        159 => Some(Box::new(AnalogSwitchElm::from_dump(x, y, x2, y2, f, toks))),
        160 => Some(Box::new(AnalogSwitch2Elm::from_dump(x, y, x2, y2, f, toks))),
        161 => Some(Box::new(PhaseCompElm::from_dump(x, y, x2, y2, f, toks))),
        163 => Some(Box::new(RingCounterElm::from_dump(x, y, x2, y2, f, toks))),
        164 => Some(Box::new(CounterElm::from_dump(x, y, x2, y2, f, toks))),
        165 => Some(Box::new(TimerElm::from_dump(x, y, x2, y2, f, toks))),
        166 => Some(Box::new(DACRealElm::from_dump(x, y, x2, y2, f, toks))),
        167 => Some(Box::new(ADCElm::from_dump(x, y, x2, y2, f, toks))),
        168 => Some(Box::new(LatchElm::from_dump(x, y, x2, y2, f, toks))),
        169 => Some(Box::new(TappedTransformerElm::from_dump(x, y, x2, y2, f, toks))),
        170 => Some(Box::new(SweepElm::from_dump(x, y, x2, y2, f, toks))),
        171 => Some(Box::new(TransLineElm::from_dump(x, y, x2, y2, f, toks))),
        172 => Some(Box::new(VarRailElm::from_dump(x, y, x2, y2, f, toks))),
        173 => Some(Box::new(TriodeElm::from_dump(x, y, x2, y2, f, toks))),
        174 => Some(Box::new(PotElm::from_dump(x, y, x2, y2, f, toks))),
        175 => Some(Box::new(TunnelDiodeElm::from_dump(x, y, x2, y2, f, toks))),
        176 => Some(Box::new(VaractorElm::from_dump(x, y, x2, y2, f, toks, models))),
        177 => Some(Box::new(SCRElm::from_dump(x, y, x2, y2, f, toks))),
        178 => Some(Box::new(RelayElm::from_dump(x, y, x2, y2, f, toks))),
        179 => Some(Box::new(CC2Elm::from_dump(x, y, x2, y2, f, toks))),
        180 => Some(Box::new(TriStateElm::from_dump(x, y, x2, y2, f, toks))),
        181 => Some(Box::new(LampElm::from_dump(x, y, x2, y2, f, toks))),
        182 => Some(Box::new(SchmittElm::from_dump(x, y, x2, y2, f, toks))),
        183 => Some(Box::new(InvertingSchmittElm::from_dump(x, y, x2, y2, f, toks))),
        184 => Some(Box::new(MultiplexerElm::from_dump(x, y, x2, y2, f, toks))),
        185 => Some(Box::new(DeMultiplexerElm::from_dump(x, y, x2, y2, f, toks))),
        186 => Some(Box::new(PisoShiftElm::from_dump(x, y, x2, y2, f, toks))),
        187 => Some(Box::new(SparkGapElm::from_dump(x, y, x2, y2, f, toks))),
        188 => Some(Box::new(SeqGenElm::from_dump(x, y, x2, y2, f, toks))),
        189 => Some(Box::new(SipoShiftElm::from_dump(x, y, x2, y2, f, toks))),
        193 => Some(Box::new(TFlipFlopElm::from_dump(x, y, x2, y2, f, toks))),
        194 => Some(Box::new(MonostableElm::from_dump(x, y, x2, y2, f, toks))),
        195 => Some(Box::new(HalfAdderElm::from_dump(x, y, x2, y2, f, toks))),
        196 => Some(Box::new(FullAdderElm::from_dump(x, y, x2, y2, f, toks))),
        197 => Some(Box::new(SevenSegDecoderElm::from_dump(x, y, x2, y2, f, toks))),
        200 => Some(Box::new(AMElm::from_dump(x, y, x2, y2, f, toks))),
        201 => Some(Box::new(FMElm::from_dump(x, y, x2, y2, f, toks))),
        203 => Some(Box::new(DiacElm::from_dump(x, y, x2, y2, f, toks))),
        206 => Some(Box::new(TriacElm::from_dump(x, y, x2, y2, f, toks))),
        207 => Some(Box::new(LabeledNodeElm::from_dump(x, y, x2, y2, f, toks))),
        208 => Some(Box::new(CustomLogicElm::from_dump(x, y, x2, y2, f, toks, cl_models))),
        210 => Some(Box::new(DataRecorderElm::from_dump(x, y, x2, y2, f, toks))),
        211 => Some(Box::new(AudioOutputElm::from_dump(x, y, x2, y2, f, toks))),
        212 => Some(Box::new(VCVSElm::from_dump(x, y, x2, y2, f, toks))),
        213 => Some(Box::new(VCCSElm::from_dump(x, y, x2, y2, f, toks))),
        214 => Some(Box::new(CCVSElm::from_dump(x, y, x2, y2, f, toks))),
        215 => Some(Box::new(CCCSElm::from_dump(x, y, x2, y2, f, toks))),
        216 => Some(Box::new(OhmMeterElm::from_dump(x, y, x2, y2, f, toks))),
        350 => Some(Box::new(ThermistorNTCElm::from_dump(x, y, x2, y2, f, toks))),
        368 => Some(Box::new(TestPointElm::from_dump(x, y, x2, y2, f, toks))),
        370 => Some(Box::new(AmmeterElm::from_dump(x, y, x2, y2, f, toks))),
        374 => Some(Box::new(LDRElm::from_dump(x, y, x2, y2, f, toks))),
        400 => Some(Box::new(DarlingtonElm::from_dump(x, y, x2, y2, f, toks, models))),
        401 => Some(Box::new(ComparatorElm::from_dump(x, y, x2, y2, f, toks))),
        402 => Some(Box::new(OTAElm::from_dump(x, y, x2, y2, f, toks))),
        403 => Some(Box::new(ScopeElmElm::from_dump(x, y, x2, y2, f, toks))),
        404 => Some(Box::new(FuseElm::from_dump(x, y, x2, y2, f, toks))),
        405 => Some(Box::new(LedArrayElm::from_dump(x, y, x2, y2, f, toks, models))),
        406 => Some(Box::new(CustomTransformerElm::from_dump(x, y, x2, y2, f, toks))),
        407 => Some(Box::new(OptocouplerElm::from_dump(x, y, x2, y2, f, toks, models))),
        408 => Some(Box::new(StopTriggerElm::from_dump(x, y, x2, y2, f, toks))),
        409 => Some(Box::new(OpAmpRealElm::from_dump(x, y, x2, y2, f, toks))),
        410 => Some(Box::new(CustomCompositeElm::from_dump(x, y, x2, y2, f, toks, cc_models))),
        411 => Some(Box::new(AudioInputElm::from_dump(x, y, x2, y2, f, toks))),
        412 => Some(Box::new(CrystalElm::from_dump(x, y, x2, y2, f, toks))),
        413 => Some(Box::new(SRAMElm::from_dump(x, y, x2, y2, f, toks))),
        414 => Some(Box::new(TimeDelayRelayElm::from_dump(x, y, x2, y2, f, toks))),
        415 => Some(Box::new(DcMotorElm::from_dump(x, y, x2, y2, f, toks))),
        416 => Some(Box::new(MBBSwitchElm::from_dump(x, y, x2, y2, f, toks))),
        _ => Some(Box::new(RawElm::from_dump(tint, x, y, x2, y2, f, toks.rest_joined()))),
    }
}

// port of CirSim.readCircuit
pub fn read_circuit(text: &str) -> Result<LoadedCircuit, String> {
    let mut lc = LoadedCircuit {
        options: Options::default(),
        elms: Vec::new(),
        models: ModelRegistry::new(),
        scope_lines: Vec::new(),
        custom_logic_lines: Vec::new(),
        custom_composite_lines: Vec::new(),
        adjustable_lines: Vec::new(),
        hint: None,
    };
    let mut cl_models: Vec<CustomLogicModel> = Vec::new();
    let mut cc_models: Vec<CustomCompositeModel> = Vec::new();
    for raw_line in text.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        let mut toks = Toks::new(line);
        let type_tok = match toks.next_str() {
            Some(t) => t.to_string(),
            None => continue,
        };
        let tint_char = type_tok.chars().next().unwrap();
        let tint = tint_char as u32;
        match tint_char {
            'o' => {
                lc.scope_lines.push(line.trim().to_string());
                continue;
            }
            'h' => {
                if let (Some(a), Some(b), Some(c)) =
                    (toks.next_i32(), toks.next_i32(), toks.next_i32())
                {
                    lc.hint = Some((a, b, c));
                }
                continue;
            }
            '$' => {
                if let Some(o) = read_options(&mut toks) {
                    lc.options = o;
                }
                continue;
            }
            '!' => {
                lc.custom_logic_lines.push(line.trim().to_string());
                if let Some(m) = CustomLogicModel::from_line(line) {
                    cl_models.push(m);
                }
                continue;
            }
            '%' | '?' | 'B' => continue,
            _ => {}
        }
        // if first character is a digit then parse the type as a number
        let tint = if tint_char.is_ascii_digit() {
            match type_tok.parse::<u32>() {
                Ok(n) => n,
                Err(_) => continue,
            }
        } else {
            tint
        };
        match tint {
            34 => {
                lc.models.undump_diode(&mut toks);
                continue;
            }
            32 => {
                lc.models.undump_transistor(&mut toks);
                continue;
            }
            38 => {
                lc.adjustable_lines.push(toks.rest_joined());
                continue;
            }
            0x2e /* '.' */ => {
                lc.custom_composite_lines.push(line.trim().to_string());
                if let Some(m) = CustomCompositeModel::from_line(line) {
                    cc_models.push(m);
                }
                continue;
            }
            _ => {}
        }
        let (x1, y1, x2, y2, f) = match (
            toks.next_i32(),
            toks.next_i32(),
            toks.next_i32(),
            toks.next_i32(),
            toks.next_i32(),
        ) {
            (Some(a), Some(b), Some(c), Some(d), Some(e)) => (a, b, c, d, e as u32),
            _ => continue,
        };
        let mut ce = match create_from_dump(
            tint,
            x1,
            y1,
            x2,
            y2,
            f,
            &mut toks,
            &mut lc.models,
            &cl_models,
            &cc_models,
        ) {
            Some(e) => e,
            None => continue,
        };
        ce.set_points();
        lc.elms.push(ce);
    }
    Ok(lc)
}

// port of CircuitElm.dump(): type + x y x2 y2 flags + extra
pub fn dump_elm(ce: &dyn CircuitElm) -> String {
    let t = ce.dump_type();
    let b = ce.base();
    let mut s = if t < 127 {
        format!("{} ", char::from_u32(t).unwrap_or('?'))
    } else {
        format!("{} ", t)
    };
    s.push_str(&format!("{} {} {} {} {}", b.x, b.y, b.x2, b.y2, ce.dump_flags()));
    let extra = ce.dump_extra();
    if !extra.is_empty() {
        s.push(' ');
        s.push_str(&extra);
    }
    s
}

// port of CirSim.dumpCircuit
pub fn dump_circuit(
    options: &Options,
    elms: &mut [Box<dyn CircuitElm>],
    models: &mut ModelRegistry,
    scope_lines: &[String],
    adjustable_lines: &[String],
    hint: Option<(i32, i32, i32)>,
) -> String {
    models.clear_dumped_flags();
    for ce in elms.iter_mut() {
        ce.clear_dumped_flags();
    }
    let mut seen_models: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut f = 0;
    if options.dots {
        f |= 1;
    }
    if options.small_grid {
        f |= 2;
    }
    if !options.show_volts {
        f |= 4;
    }
    if options.show_power {
        f |= 8;
    }
    if !options.show_values {
        f |= 16;
    }
    if options.adjust_time_step {
        f |= 64;
    }
    let mut dump = format!(
        "$ {} {} {} {} {} {} {}\n",
        f,
        fmt_f64(options.max_time_step),
        // Java dumps iterCount = 0.1*exp((speed-61)/24), not the speedBar int
        fmt_f64(iter_count_to_f64(options.iter_count)),
        options.current_bar,
        fmt_f64(options.voltage_range),
        options.power_bar,
        fmt_f64(options.min_time_step)
    );
    for ce in elms.iter_mut() {
        if let Some(m) = ce.dump_model(models) {
            if !m.is_empty() && seen_models.insert(m.clone()) {
                dump.push_str(&m);
                dump.push('\n');
            }
        }
        dump.push_str(&dump_elm(ce.as_ref()));
        dump.push('\n');
    }
    for s in scope_lines {
        dump.push_str(s);
        dump.push('\n');
    }
    for s in adjustable_lines {
        dump.push_str("38 ");
        dump.push_str(s);
        dump.push('\n');
    }
    if let Some((h, i1, i2)) = hint {
        dump.push_str(&format!("h {} {} {}\n", h, i1, i2));
    }
    dump
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_matches_java() {
        let mut t = Toks::new("r 208 112 272 112 0 1000");
        assert_eq!(t.next_str(), Some("r"));
        assert_eq!(t.next_i32(), Some(208));
        let mut t = Toks::new("a+b  c\td");
        assert_eq!(t.next_str(), Some("a"));
        assert_eq!(t.next_str(), Some("b"));
        assert_eq!(t.next_str(), Some("c"));
        assert_eq!(t.next_str(), Some("d"));
        assert_eq!(t.next_str(), None);
    }

    #[test]
    fn escape_round_trip() {
        for s in ["", "hello world", "a+b=c#d&e", "line1\nline2\r\\x"] {
            assert_eq!(unescape(&escape(s)), s);
        }
        assert_eq!(escape(""), "\\0");
        assert_eq!(escape("a b"), "a\\sb");
    }

    #[test]
    fn fmt_f64_styles() {
        assert_eq!(fmt_f64(5e-6), "5.0E-6");
        assert_eq!(fmt_f64(1000.0), "1000.0");
        assert_eq!(fmt_f64(0.5), "0.5");
        assert_eq!(fmt_f64(1.5e8), "1.5E8");
        for v in [5e-6_f64, 50e-12, 1000.0, 0.123456789, -2.5e8] {
            assert!((fmt_f64(v).parse::<f64>().unwrap() - v).abs() < v.abs() * 1e-12 + 1e-300);
        }
    }

    #[test]
    fn options_line_round_trip() {
        // speed 117 is stored as iterCount 0.1*exp((117-61)/24) ~= 1.03123
        let text = "$ 1 5.0E-6 1.0312258501325766 50 5.0 50 5.0E-11\n";
        let lc = read_circuit(text).unwrap();
        assert!(lc.options.dots);
        assert!(lc.options.show_volts);
        assert!(!lc.options.adjust_time_step);
        assert_eq!(lc.options.max_time_step, 5e-6);
        assert_eq!(lc.options.iter_count, 117);
        assert_eq!(lc.options.min_time_step, 5e-11);
        let dumped = dump_circuit(
            &lc.options,
            &mut [],
            &mut ModelRegistry::new(),
            &[],
            &[],
            None,
        );
        assert_eq!(dumped, "$ 1 5.0E-6 1.0312258501325766 50 5.0 50 5.0E-11\n");
    }

    #[test]
    fn simple_circuit_round_trip() {
        let text = "\
$ 0 5.0E-6 117 50 5.0 50 5.0E-11
v 112 64 112 144 0 0 0 0 0 0
r 112 64 208 64 0 100
g 208 144 208 160 0 0
w 208 64 208 144 0
";
        let mut lc = read_circuit(text).unwrap();
        assert_eq!(lc.elms.len(), 4);
        assert_eq!(lc.elms[0].kind(), crate::elm::ElmKind::Voltage);
        assert_eq!(lc.elms[1].kind(), crate::elm::ElmKind::Resistor);
        assert_eq!(lc.elms[2].kind(), crate::elm::ElmKind::Ground);
        assert_eq!(lc.elms[3].kind(), crate::elm::ElmKind::Wire);
        let dumped = dump_circuit(
            &lc.options,
            &mut lc.elms,
            &mut lc.models,
            &lc.scope_lines.clone(),
            &lc.adjustable_lines.clone(),
            lc.hint,
        );
        let mut lc2 = read_circuit(&dumped).unwrap();
        assert_eq!(lc2.elms.len(), 4);
        let d2 = dump_circuit(
            &lc2.options,
            &mut lc2.elms,
            &mut lc2.models,
            &lc2.scope_lines.clone(),
            &lc2.adjustable_lines.clone(),
            lc2.hint,
        );
        assert_eq!(dumped, d2);
    }

    #[test]
    fn nonlinear_elm_round_trip() {
        let text = "\
$ 0 5.0E-6 117 50 5.0 50 5.0E-11
d 160 64 160 128 2 default
162 192 64 192 128 2 default 1 0 0 0.01
z 224 64 224 128 2 default-zener
t 256 96 304 96 0 1 0 0 100 default
f 336 96 384 96 32 1.5 0.02
a 416 96 512 96 8 15 -15 1e6 0 0 100000
";
        let mut lc = read_circuit(text).unwrap();
        assert_eq!(lc.elms.len(), 6);
        use crate::elm::ElmKind::*;
        assert_eq!(lc.elms[0].kind(), Diode);
        assert_eq!(lc.elms[1].kind(), Led);
        assert_eq!(lc.elms[2].kind(), Zener);
        assert_eq!(lc.elms[3].kind(), NTransistor);
        assert_eq!(lc.elms[4].kind(), NMosfet);
        assert_eq!(lc.elms[5].kind(), OpAmp);
        let dumped = dump_circuit(
            &lc.options,
            &mut lc.elms,
            &mut lc.models,
            &lc.scope_lines.clone(),
            &lc.adjustable_lines.clone(),
            lc.hint,
        );
        let mut lc2 = read_circuit(&dumped).unwrap();
        assert_eq!(lc2.elms.len(), 6);
        let d2 = dump_circuit(
            &lc2.options,
            &mut lc2.elms,
            &mut lc2.models,
            &lc2.scope_lines.clone(),
            &lc2.adjustable_lines.clone(),
            lc2.hint,
        );
        assert_eq!(dumped, d2);
    }

    #[test]
    fn gate_probe_output_round_trip() {
        let text = "\
$ 0 5.0E-6 117 50 5.0 50 5.0E-11
150 96 96 208 96 0 2 0 5
151 96 192 208 192 2 3 5 3.3
152 96 288 208 288 0 4 0 5
153 96 384 208 384 0 2 0 5
154 96 480 208 480 0 2 0 5
p 304 96 368 96 1 0 0
O 304 192 368 192 1 2
";
        let mut lc = read_circuit(text).unwrap();
        assert_eq!(lc.elms.len(), 7);
        use crate::elm::ElmKind::*;
        assert_eq!(lc.elms[0].kind(), AndGate);
        assert_eq!(lc.elms[1].kind(), NandGate);
        assert_eq!(lc.elms[2].kind(), OrGate);
        assert_eq!(lc.elms[3].kind(), NorGate);
        assert_eq!(lc.elms[4].kind(), XorGate);
        assert_eq!(lc.elms[5].kind(), Probe);
        assert_eq!(lc.elms[6].kind(), Output);
        // 3-input gate keeps its input count through the round trip
        assert_eq!(lc.elms[1].post_count(), 4);
        let dumped = dump_circuit(
            &lc.options,
            &mut lc.elms,
            &mut lc.models,
            &lc.scope_lines.clone(),
            &lc.adjustable_lines.clone(),
            lc.hint,
        );
        let mut lc2 = read_circuit(&dumped).unwrap();
        assert_eq!(lc2.elms.len(), 7);
        let d2 = dump_circuit(
            &lc2.options,
            &mut lc2.elms,
            &mut lc2.models,
            &lc2.scope_lines.clone(),
            &lc2.adjustable_lines.clone(),
            lc2.hint,
        );
        assert_eq!(dumped, d2);
    }
}
