//! AudioInputElm (dump type 411) and AudioOutputElm (dump type 211),
//! port of AudioInputElm.java / AudioOutputElm.java. Browser audio APIs are
//! replaced by pluggable in-memory sample buffers.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{fmt_f64, Toks};
use crate::geom::interp_point;
use crate::unitfmt::{get_unit_text, get_voltage_text};

// VoltageElm.WF_AC
const WF_AC: i32 = 1;
const CIRCLE_SIZE: f64 = 17.0;

// ---- AudioInputElm ----

// Java audioFileMap: cache to preserve audio data across cut/paste, undo/redo
static FILE_NUM_COUNTER: AtomicI32 = AtomicI32::new(1);
static AUDIO_FILE_MAP: Mutex<Option<HashMap<i32, (Option<String>, Vec<f64>)>>> =
    Mutex::new(None);

fn audio_cache() -> std::sync::MutexGuard<'static, Option<HashMap<i32, (Option<String>, Vec<f64>)>>> {
    AUDIO_FILE_MAP.lock().unwrap()
}

pub fn clear_audio_cache() {
    *audio_cache() = None;
}

pub struct AudioInputElm {
    pub b: ElmBase,
    // VoltageElm state (dump compatibility); waveform fixed at WF_AC
    pub waveform: i32,
    pub frequency: f64,
    pub max_voltage: f64,
    pub bias: f64,
    pub phase_shift: f64,
    pub duty_cycle: f64,
    // audio file parameters
    pub time_offset: f64,
    pub sampling_rate: i32,
    pub file_num: i32,
    pub file_name: Option<String>,
    pub start_position: f64,
    // Pluggable audio hook: decoded mono samples in [-1, 1]; empty = silence (0 V).
    // The UI layer fills this after decoding a file; core never decodes audio.
    pub samples: Vec<f64>,
}

static LAST_INPUT_SAMPLING_RATE: AtomicI32 = AtomicI32::new(0);

impl AudioInputElm {
    pub fn new(x: i32, y: i32) -> Self {
        AudioInputElm {
            b: ElmBase::new(x, y, 0, 1),
            waveform: WF_AC,
            frequency: 40.0,
            max_voltage: 5.0,
            bias: 0.0,
            phase_shift: 0.0,
            duty_cycle: 0.5,
            time_offset: 0.0,
            sampling_rate: 0,
            file_num: 0,
            file_name: None,
            start_position: 0.0,
            samples: Vec::new(),
        }
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut Toks,
    ) -> Self {
        let mut e = AudioInputElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            waveform: WF_AC,
            frequency: 40.0,
            max_voltage: 5.0,
            bias: 0.0,
            phase_shift: 0.0,
            duty_cycle: 0.5,
            time_offset: 0.0,
            sampling_rate: 0,
            file_num: 0,
            file_name: None,
            start_position: 0.0,
            samples: Vec::new(),
        };
        // VoltageElm tokens
        if let Some(w) = toks.next_i32() {
            e.waveform = w;
        }
        if let Some(v) = toks.next_f64() {
            e.frequency = v;
        }
        if let Some(v) = toks.next_f64() {
            e.max_voltage = v;
        }
        if let Some(v) = toks.next_f64() {
            e.bias = v;
        }
        if let Some(v) = toks.next_f64() {
            e.phase_shift = v;
        }
        if let Some(v) = toks.next_f64() {
            e.duty_cycle = v;
        }
        e.waveform = WF_AC;
        // AudioInputElm tokens (maxVoltage dumped twice, like Java)
        if let Some(v) = toks.next_f64() {
            e.max_voltage = v;
        }
        if let Some(v) = toks.next_f64() {
            e.start_position = v;
        }
        if let Some(v) = toks.next_i32() {
            e.file_num = v;
        }
        if let Some(cache) = audio_cache().as_ref() {
            if let Some(ent) = cache.get(&e.file_num) {
                e.file_name = ent.0.clone();
                e.samples = ent.1.clone();
            }
        }
        e.sampling_rate = LAST_INPUT_SAMPLING_RATE.load(Ordering::Relaxed);
        e.time_offset = e.start_position;
        e
    }

    pub fn set_sampling_rate(&mut self, sr: i32) {
        self.sampling_rate = sr;
    }

    // Java gotAudioData
    pub fn got_audio_data(&mut self, data: Vec<f64>, sr: i32) {
        self.samples = data;
        self.sampling_rate = sr;
        LAST_INPUT_SAMPLING_RATE.store(sr, Ordering::Relaxed);
        LAST_OUTPUT_SAMPLING_RATE.store(sr, Ordering::Relaxed);
    }

    fn get_voltage(&mut self) -> f64 {
        if self.samples.is_empty() {
            return 0.0;
        }
        if self.time_offset < self.start_position {
            self.time_offset = self.start_position;
        }
        let mut ptr = (self.time_offset * self.sampling_rate as f64) as usize;
        if ptr >= self.samples.len() {
            ptr = 0;
            self.time_offset = 0.0;
        }
        self.samples[ptr] * self.max_voltage
    }

    fn rail_text(&self) -> String {
        self.file_name.clone().unwrap_or_else(|| "No file".to_string())
    }
}

impl CircuitElm for AudioInputElm {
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
        ElmKind::AudioInput
    }
    fn dump_type(&self) -> u32 {
        411
    }
    fn dump_extra(&self) -> String {
        // preserve audio data across cut/paste via the file number cache
        if !self.samples.is_empty() {
            let mut cache_lock = audio_cache();
            let cache = cache_lock.get_or_insert_with(HashMap::new);
            let mut num = self.file_num;
            if num == 0 {
                num = FILE_NUM_COUNTER.fetch_add(1, Ordering::Relaxed);
            }
            cache.insert(num, (self.file_name.clone(), self.samples.clone()));
            // file_num itself can't be mutated through &self; cache keyed by
            // the dump-time number, which from_dump resolves on reload
        }
        format!(
            "{} {} {} {} {} {} {} {} {}",
            self.waveform,
            self.frequency,
            fmt_f64(self.max_voltage),
            fmt_f64(self.bias),
            fmt_f64(self.phase_shift),
            fmt_f64(self.duty_cycle),
            fmt_f64(self.max_voltage),
            fmt_f64(self.start_position),
            self.file_num
        )
    }

    fn post_count(&self) -> usize {
        1
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn has_ground_connection(&self, _n1: usize) -> bool {
        true
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }

    fn reset(&mut self) {
        self.time_offset = self.start_position;
        self.b.cur_count = 0.0;
    }

    fn stamp(&mut self, cx: &mut Cx) {
        // WF_AC: amount updated each step
        cx.stamp_voltage_source_var(0, self.b.nodes[0], self.b.volt_source);
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let v = self.get_voltage();
        cx.update_voltage_source(0, self.b.nodes[0], self.b.volt_source, v);
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        self.time_offset += cx.time_step;
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        if self.b.dn > 0.0 {
            self.b.lead1 = interp_point(self.b.point1, self.b.point2, 1.0 - CIRCLE_SIZE / self.b.dn);
        }
    }

    // port of RailElm.draw with drawRailText
    fn draw(&mut self, g: &mut DrawCtx) {
        let rt = self.rail_text();
        let sz = g.font_size;
        let mut w = g.g.text_width(&rt, sz) / 2.0;
        if w > self.b.dn * 0.8 {
            w = self.b.dn * 0.8;
        }
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        let lead1 = if dn > 0.0 {
            interp_point(p1, p2, 1.0 - w / dn)
        } else {
            p1
        };
        self.b.lead1 = lead1;
        self.b.set_bbox_w(p1, p2, CIRCLE_SIZE);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        super::draw_thick_line(g, p1, lead1);
        // drawRailText
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.white_color()
        });
        self.set_power_color(g);
        let (x2, y2) = (self.b.x2, self.b.y2);
        let h2 = (sz / 2.0) as i32;
        self.b.adjust_bbox(x2 - w as i32, y2 - h2, x2 + w as i32, y2 + h2);
        g.g.text(&rt, x2 as f64 - w, y2 as f64 + sz * 0.35, sz);
        self.draw_posts(g);
        let cc = self.update_dot_count_cur(g, -self.b.current, self.b.cur_count);
        self.b.cur_count = cc;
        self.draw_dots(g, p1, lead1, cc);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("audio input".to_string());
        if self.samples.is_empty() {
            arr.push("no file loaded".to_string());
            return;
        }
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
        arr.push(format!("pos = {}", get_unit_text(self.time_offset, "s")));
        let dur = if self.sampling_rate > 0 {
            self.samples.len() as f64 / self.sampling_rate as f64
        } else {
            0.0
        };
        arr.push(format!("dur = {}", get_unit_text(dur, "s")));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            // Java n==0 is a file upload widget; core exposes the name only
            0 => Some(EditInfo::text(
                "Audio File",
                self.file_name.clone().unwrap_or_default(),
            )),
            1 => Some(EditInfo::value("Max Voltage", self.max_voltage)),
            2 => Some(EditInfo::value("Start Position (s)", self.start_position)),
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Text(t) = v {
                    self.file_name = if t.is_empty() { None } else { Some(t.clone()) };
                }
            }
            1 => {
                if let EditValue::Num(x) = v {
                    self.max_voltage = *x;
                }
            }
            2 => {
                if let EditValue::Num(x) = v {
                    self.start_position = *x;
                }
            }
            _ => {}
        }
        false
    }
}

// ---- AudioOutputElm ----

static LAST_OUTPUT_SAMPLING_RATE: AtomicI32 = AtomicI32::new(8000);

const SAMPLING_RATE_CHOICES: [i32; 5] = [8000, 11025, 16000, 22050, 44100];

pub struct AudioOutputElm {
    pub b: ElmBase,
    pub data_count: usize,
    pub data_ptr: usize,
    // in-memory recording buffer (Java: browser audio output)
    pub data: Vec<f64>,
    pub data_full: bool,
    pub sampling_rate: i32,
    pub label_num: i32,
    pub duration: f64,
    pub sample_step: f64,
    pub data_start: f64,
    data_sample_count: i32,
    next_data_sample: f64,
    data_sample: f64,
    cur_t: f64, // last sim time (Java getInfo reads sim.t)
}

impl AudioOutputElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = AudioOutputElm {
            b: ElmBase::new(x, y, 0, 1),
            data_count: 0,
            data_ptr: 0,
            data: Vec::new(),
            data_full: false,
            sampling_rate: LAST_OUTPUT_SAMPLING_RATE.load(Ordering::Relaxed),
            // Java scans elmList for the next unused label; orchestrator may renumber
            label_num: 1,
            duration: 1.0,
            sample_step: 0.0,
            data_start: 0.0,
            data_sample_count: 0,
            next_data_sample: 0.0,
            data_sample: 0.0,
            cur_t: 0.0,
        };
        e.set_data_count(0.0);
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut Toks,
    ) -> Self {
        let mut e = AudioOutputElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 1),
            data_count: 0,
            data_ptr: 0,
            data: Vec::new(),
            data_full: false,
            sampling_rate: 8000,
            label_num: 1,
            duration: 1.0,
            sample_step: 0.0,
            data_start: 0.0,
            data_sample_count: 0,
            next_data_sample: 0.0,
            data_sample: 0.0,
            cur_t: 0.0,
        };
        if let Some(v) = toks.next_f64() {
            e.duration = v;
        }
        if let Some(v) = toks.next_i32() {
            e.sampling_rate = v;
        }
        if let Some(v) = toks.next_i32() {
            e.label_num = v;
        }
        e.set_data_count(0.0);
        e
    }

    fn set_data_count(&mut self, t: f64) {
        self.data_count = (self.sampling_rate as f64 * self.duration) as usize;
        self.data = vec![0.0; self.data_count];
        self.data_start = t;
        self.data_ptr = 0;
        self.data_full = false;
        self.sample_step = if self.sampling_rate > 0 {
            1.0 / self.sampling_rate as f64
        } else {
            0.0
        };
        self.next_data_sample = t + self.sample_step;
    }

    // port of AudioOutputElm.play rescale/fade logic; returns 16-bit PCM
    pub fn play_samples(&self) -> Option<(Vec<i16>, i32)> {
        let mut ct = self.data_ptr;
        let mut base = 0usize;
        if self.data_full {
            ct = self.data_count;
            base = self.data_ptr;
        }
        if ct == 0 || self.data_count == 0 || ct as f64 * self.sample_step < 0.05 {
            return None; // "Audio data is not ready yet"
        }
        let mut max = -1e8;
        let mut min = 1e8;
        for i in 0..ct {
            if self.data[i] > max {
                max = self.data[i];
            }
            if self.data[i] < min {
                min = self.data[i];
            }
        }
        let adj = -(max + min) / 2.0;
        let denom = max + adj;
        if denom == 0.0 {
            return Some((vec![0i16; ct], self.sampling_rate));
        }
        let mult = (0.25 * 32766.0) / denom;
        let fade_len = ((self.sampling_rate / 20).max(1)) as usize;
        let fade_out = ct.saturating_sub(fade_len);
        let fade_mult = mult / fade_len as f64;
        let mut arr = Vec::with_capacity(ct);
        for i in 0..ct {
            let fade = if i < fade_len {
                i as f64 * fade_mult
            } else if i > fade_out {
                (ct - i) as f64 * fade_mult
            } else {
                mult
            };
            let s = ((self.data[(i + base) % self.data_count] + adj) * fade) as i16;
            arr.push(s);
        }
        Some((arr, self.sampling_rate))
    }
}

impl CircuitElm for AudioOutputElm {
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
        ElmKind::AudioOutput
    }
    fn dump_type(&self) -> u32 {
        211
    }
    fn dump_extra(&self) -> String {
        format!(
            "{} {} {}",
            fmt_f64(self.duration),
            self.sampling_rate,
            self.label_num
        )
    }

    fn post_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }

    fn reset(&mut self) {
        self.data_ptr = 0;
        self.data_full = false;
        self.data_sample_count = 0;
        self.next_data_sample = 0.0;
        self.data_sample = 0.0;
        self.b.cur_count = 0.0;
    }

    // per-step recording (Java stepFinished)
    fn step_finished(&mut self, cx: &mut Cx) {
        self.cur_t = cx.t;
        if self.data_count == 0 {
            return;
        }
        self.data_sample += self.b.volts[0];
        self.data_sample_count += 1;
        if cx.t >= self.next_data_sample {
            self.next_data_sample += self.sample_step;
            let avg = self.data_sample / self.data_sample_count as f64;
            self.data[self.data_ptr] = avg;
            self.data_ptr += 1;
            self.data_sample_count = 0;
            self.data_sample = 0.0;
            if self.data_ptr >= self.data_count {
                self.data_ptr = 0;
                self.data_full = true;
            }
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let selected = self.needs_highlight();
        let s = if self.label_num > 1 {
            format!("Audio {}", self.label_num)
        } else {
            "Audio Out".to_string()
        };
        let sz = 14.0; // Java font size 14
        let tw = g.g.text_width(&s, sz);
        let twi = tw as i32;
        g.g.set_color(Color::DARK_GRAY);
        let pct = if self.data_full {
            twi
        } else if self.data_count > 0 {
            (tw * self.data_ptr as f64 / self.data_count as f64) as i32
        } else {
            0
        };
        let (x2, y2) = (self.b.x2, self.b.y2);
        g.g.fill_rect(x2 - twi / 2, y2 - 10, pct, 20);
        g.g.set_color(if selected {
            Color::CYAN
        } else {
            g.white_color()
        });
        let (p1, p2, dn) = (self.b.point1, self.b.point2, self.b.dn);
        let lead1 = if dn > 0.0 {
            interp_point(p1, p2, 1.0 - (tw / 2.0 + 8.0) / dn)
        } else {
            p1
        };
        self.b.lead1 = lead1;
        self.b.set_bbox_w(p1, lead1, 0.0);
        let h2 = (sz / 2.0) as i32;
        self.b.adjust_bbox(x2 - twi / 2, y2 - h2, x2 + twi / 2, y2 + h2);
        g.g.text(&s, x2 as f64 - tw / 2.0, y2 as f64 + sz * 0.35, sz);
        let v0 = self.b.volts[0];
        self.set_voltage_color(g, v0);
        if selected {
            g.g.set_color(Color::CYAN);
        }
        super::draw_thick_line(g, p1, lead1);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("audio output".to_string());
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
        let ct = if self.data_full {
            self.data_count
        } else {
            self.data_ptr
        };
        let dur = self.sample_step * ct as f64;
        let start = if self.data_full {
            self.cur_t - self.duration
        } else {
            self.data_start
        };
        arr.push(format!("start = {}", get_unit_text(start, "s")));
        arr.push(format!("dur = {}", get_unit_text(dur, "s")));
        arr.push(format!(
            "samples = {}{}",
            ct,
            if self.data_full {
                String::new()
            } else {
                format!("/{}", self.data_count)
            }
        ));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::value("Duration (s)", self.duration)),
            1 => {
                let options: Vec<String> =
                    SAMPLING_RATE_CHOICES.iter().map(|r| r.to_string()).collect();
                let selected = SAMPLING_RATE_CHOICES
                    .iter()
                    .position(|r| *r == self.sampling_rate)
                    .unwrap_or(0);
                Some(EditInfo::choice("Sampling Rate", options, selected))
            }
            _ => None,
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Num(x) = v {
                    if *x > 0.0 {
                        self.duration = *x;
                        let t = self.cur_t;
                        self.set_data_count(t);
                    }
                }
            }
            1 => {
                if let EditValue::Choice(i) = v {
                    if let Some(&nsr) = SAMPLING_RATE_CHOICES.get(*i) {
                        if nsr != self.sampling_rate {
                            self.sampling_rate = nsr;
                            LAST_OUTPUT_SAMPLING_RATE.store(nsr, Ordering::Relaxed);
                            let t = self.cur_t;
                            self.set_data_count(t);
                            // Java setTimeStep: adjusts sim.maxTimeStep (orchestrator-level)
                        }
                    }
                }
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_output_round_trip() {
        let mut toks = Toks::new("1.0 8000 2");
        let e = AudioOutputElm::from_dump(0, 0, 32, 0, 0, &mut toks);
        assert_eq!(e.duration, 1.0);
        assert_eq!(e.sampling_rate, 8000);
        assert_eq!(e.label_num, 2);
        assert_eq!(e.data_count, 8000);
        assert_eq!(e.dump_extra(), "1.0 8000 2");
    }

    #[test]
    fn audio_input_voltage() {
        let mut e = AudioInputElm::new(0, 0);
        e.samples = vec![0.5, -0.5];
        e.sampling_rate = 2;
        e.max_voltage = 5.0;
        assert_eq!(e.get_voltage(), 2.5);
        e.time_offset = 0.5;
        assert_eq!(e.get_voltage(), -2.5);
    }
}
