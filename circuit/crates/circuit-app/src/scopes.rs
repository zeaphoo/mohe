//! Scopes: bottom-docked waveform display, with FFT and XY modes.
//! Port of Scope.java: per-timestep sampling into a min/max ring buffer,
//! advancing one point every maxTimeStep*speed sim-seconds.

use circuit_core::sim::Simulator;
use egui::{Color32, Pos2, Rect, Stroke};

pub const VAL_VOLTAGE: usize = 0;
pub const VAL_CURRENT: usize = 3;
pub const VAL_POWER: usize = 7;

// Java ScopePlot: min/max values per sample, ring buffer of pow2 size
struct PlotBuf {
    min_values: Vec<f64>,
    max_values: Vec<f64>,
    ptr: usize,
    count: usize, // scopePointCount
    last_update_time: f64,
    last_value: f64,
    ac_last_out: f64,
    ac_alpha: f64,
    ac_coupled: bool,
    old_speed: usize,
}

impl PlotBuf {
    // empty ring; reset() allocates on the first draw
    fn empty() -> Self {
        PlotBuf {
            min_values: Vec::new(),
            max_values: Vec::new(),
            ptr: 0,
            count: 0,
            last_update_time: 0.0,
            last_value: 0.0,
            ac_last_out: 0.0,
            ac_alpha: 1.0,
            ac_coupled: false,
            old_speed: 0,
        }
    }

    // Java ScopePlot.reset(spc, sp, full): reallocate ring, keep old data when
    // possible and not full; throw data away when speed changed (but keep
    // lastUpdateTime, like Java).
    fn reset(&mut self, count: usize, speed: usize, full: bool, sim_t: f64) {
        let old_count = self.count;
        let old_speed = self.old_speed;
        self.count = count;
        self.old_speed = speed;
        self.ac_alpha = 1.0 - 1.0 / (1.15 * speed.max(1) as f64 * count.max(1) as f64);
        let old_min = std::mem::replace(&mut self.min_values, vec![0.0; count]);
        let old_max = std::mem::replace(&mut self.max_values, vec![0.0; count]);
        let old_count = if old_speed != speed { 0 } else { old_count };
        if !old_min.is_empty() && !full {
            // preserve old data (Java index remapping)
            let n = count.min(old_count);
            for i in 0..n {
                let i1 = (-(i as isize)) & (count as isize - 1);
                let i2 = (self.ptr as isize - i as isize) & (old_count as isize - 1);
                self.min_values[i1 as usize] = old_min[i2 as usize];
                self.max_values[i1 as usize] = old_max[i2 as usize];
            }
        } else {
            self.last_update_time = sim_t;
        }
        self.ptr = 0;
    }

    // Java ScopePlot.timeStep()
    fn time_step(&mut self, v: f64, t: f64, max_time_step: f64, speed: usize) {
        // the ring is only allocated on the first draw(); a scope added
        // from a menu may get timeStep() calls before that (scopes.rs:76 crash)
        if self.count == 0 {
            return;
        }
        let new_ac = self.ac_alpha * (self.ac_last_out + v - self.last_value);
        self.last_value = v;
        self.ac_last_out = new_ac;
        let v = if self.ac_coupled { new_ac } else { v };
        if v < self.min_values[self.ptr] {
            self.min_values[self.ptr] = v;
        }
        if v > self.max_values[self.ptr] {
            self.max_values[self.ptr] = v;
        }
        let interval = max_time_step * speed as f64;
        if interval <= 0.0 {
            return;
        }
        if t - self.last_update_time >= interval {
            self.ptr = (self.ptr + 1) & (self.count - 1);
            self.min_values[self.ptr] = v;
            self.max_values[self.ptr] = v;
            self.last_update_time += interval;
        }
    }

    // Java ScopePlot.startIndex(w)
    fn start_index(&self, w: usize) -> usize {
        self.ptr + self.count - w
    }
}

// Java Scope units
const UNITS_V: usize = 0;
const UNITS_A: usize = 1;
const UNITS_W: usize = 2;
const UNITS_OHMS: usize = 3;

// Java CircuitElm.getScopeUnits
fn units_of(value: usize) -> usize {
    match value {
        VAL_CURRENT => UNITS_A,
        VAL_POWER => UNITS_W,
        2 => UNITS_OHMS, // VAL_R
        _ => UNITS_V,
    }
}

// Java ScopePlot.colors / drawPlot color: V=positiveColor(green),
// A=yellow, W/OHMS=white
fn unit_color(units: usize) -> Color32 {
    match units {
        UNITS_A => Color32::from_rgb(255, 255, 0),
        UNITS_W | UNITS_OHMS => Color32::WHITE,
        _ => Color32::from_rgb(0, 255, 0),
    }
}

pub struct Scope {
    pub elm: usize,
    pub value: usize,
    pub speed: usize, // sim timesteps per pixel (Java scopePlotSpeed)
    pub fft: bool,
    pub xy_elm: Option<usize>,
    pub xy_value: usize,
    pub settings_open: bool,
    plot: PlotBuf,
    xy_plot: PlotBuf,
    // key used to detect elm/value/speed changes that need a full reset
    key_elm: usize,
    key_value: usize,
    // Java Scope per-units auto scale (scale[UNITS_*]), init like initialize()
    scale: [f64; 4],
    reduce_range: [bool; 4],
    show_negative: bool,
    max_scale: bool,
    scope_time_step: f64,
    // Java Scope scaleX/scaleY for XY plots (initialize: 5 / .1)
    scale_x: f64,
    scale_y: f64,
}

impl Scope {
    pub fn new(elm: usize) -> Self {
        Scope {
            elm,
            value: VAL_VOLTAGE,
            speed: 64,
            fft: false,
            xy_elm: None,
            xy_value: VAL_VOLTAGE,
            settings_open: false,
            plot: PlotBuf::empty(),
            xy_plot: PlotBuf::empty(),
            key_elm: elm,
            key_value: VAL_VOLTAGE,
            scale: [5.0, 0.1, 5.0, 5.0],
            reduce_range: [false; 4],
            show_negative: false,
            max_scale: false,
            scope_time_step: 0.0,
            scale_x: 5.0,
            scale_y: 0.1,
        }
    }

    // number of collected samples (ring occupancy), for tests
    pub fn plot_count(&self) -> usize {
        self.plot.count
    }

    // Java Scope.resetGraph(true): clear all collected data; the next
    // draw() reallocates the ring and restarts sampling from sim.t
    pub fn reset_graph(&mut self) {
        self.show_negative = false;
        self.key_elm = usize::MAX;
        self.key_value = usize::MAX;
    }

    pub fn title(&self, sim: &Simulator) -> String {
        if self.elm >= sim.elms.len() {
            return "scope".into();
        }
        let mut info = Vec::new();
        sim.elms[self.elm].get_info(&mut info);
        let name = info.first().cloned().unwrap_or_default();
        match self.value {
            VAL_CURRENT => format!("{name} current"),
            VAL_POWER => format!("{name} power"),
            _ => format!("{name} voltage"),
        }
    }

    // Java ScopePlot.timeStep(), called once per simulation timestep
    pub fn time_step(&mut self, sim: &Simulator) {
        if self.elm >= sim.elms.len() {
            return;
        }
        let v = sim.elms[self.elm].get_scope_value(self.value);
        let t = sim.cx.t;
        let mt = sim.max_time_step;
        self.plot.time_step(v, t, mt, self.speed);
        if let Some(xe) = self.xy_elm {
            if xe < sim.elms.len() {
                let xv = sim.elms[xe].get_scope_value(self.xy_value);
                self.xy_plot.time_step(xv, t, mt, self.speed);
                // Java Scope.timeStep(): double XY scales when out of range
                while xv > self.scale_x || xv < -self.scale_x {
                    self.scale_x *= 2.0;
                }
                while v > self.scale_y || v < -self.scale_y {
                    self.scale_y *= 2.0;
                }
            }
        }
    }

    // Java Scope.resetGraph(): ring size = pow2 > width; full reset when the
    // source elm/value changed, otherwise preserve data across resize.
    pub fn ensure_size(&mut self, width: usize, sim: &Simulator) {
        if width < 2 {
            return;
        }
        let mut count = 1usize;
        while count <= width {
            count *= 2;
        }
        let full = self.key_elm != self.elm || self.key_value != self.value;
        self.key_elm = self.elm;
        self.key_value = self.value;
        // Java draw(): reset graph when maxTimeStep changed
        let timestep_changed =
            self.scope_time_step != 0.0 && self.scope_time_step != sim.max_time_step;
        if self.scope_time_step == 0.0 || timestep_changed {
            self.scope_time_step = sim.max_time_step;
        }
        let sim_t = sim.cx.t;
        let reset_plot = self.plot.count != count || full || self.plot.old_speed != self.speed || timestep_changed;
        let reset_xy = self.xy_elm.is_some()
            && (self.xy_plot.count != count
                || full
                || self.xy_plot.old_speed != self.speed
                || timestep_changed);
        if reset_plot || reset_xy {
            // Java resetGraph() clears showNegative on every graph reset
            self.show_negative = false;
        }
        if reset_plot {
            self.plot.reset(count, self.speed, full, sim_t);
        }
        if reset_xy {
            self.xy_plot.reset(count, self.speed, full, sim_t);
        }
    }

    // Java multa[] grid-step sequence {2.0, 2.5, 2.0}
    fn multa(ptr: usize) -> f64 {
        [2.0, 2.5, 2.0][ptr % 3]
    }

    // Java Scope.calcPlotScale: per-units scale, doubles in powers of two
    fn calc_plot_scale(&mut self, units: usize, start: usize, w: usize) {
        let mut max = 0.0f64;
        for i in 0..w {
            let ip = (i + start) & (self.plot.count - 1);
            if self.plot.max_values[ip] > max {
                max = self.plot.max_values[ip];
            }
            if self.plot.min_values[ip] < -max {
                max = -self.plot.min_values[ip];
            }
        }
        let mut grid_max = self.scale[units];
        while max > grid_max {
            grid_max *= 2.0;
        }
        self.scale[units] = grid_max;
    }

    // Java Scope.calcMaxAndMin over the visible window
    fn visible_extents(&self, start: usize, w: usize) -> (f64, f64) {
        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        for i in 0..w {
            let ip = (i + start) & (self.plot.count - 1);
            max_v = max_v.max(self.plot.max_values[ip]);
            min_v = min_v.min(self.plot.min_values[ip]);
        }
        if w == 0 {
            (0.0, 0.0)
        } else {
            (min_v, max_v)
        }
    }

    // Java Scope.draw(): per-units scale feedback + drawPlot rendering
    pub fn draw(&mut self, ui: &mut egui::Ui, sim: &Simulator, rect: Rect) {
        self.ensure_size(rect.width() as usize, sim);
        if self.xy_elm.is_some() {
            self.draw_xy(ui, sim, rect);
            return;
        }
        if self.fft {
            self.draw_fft(ui, sim, rect);
            return;
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::BLACK);
        if rect.width() < 4.0 || self.plot.count == 0 {
            return;
        }
        let title = self.title(sim);
        painter.text(
            Pos2::new(rect.min.x + 4.0, rect.min.y + 3.0),
            egui::Align2::LEFT_TOP,
            &title,
            egui::FontId::monospace(11.0),
            Color32::LIGHT_GRAY,
        );

        let w = rect.width() as usize;
        let units = units_of(self.value);
        let start = self.plot.start_index(w);

        // Java draw(): maxScale mode resets all scales to 1e-4 first
        if self.max_scale {
            for s in self.scale.iter_mut() {
                *s = 1e-4;
            }
        }
        self.calc_plot_scale(units, start, w);
        self.reduce_range[units] = true;
        let (min_value, max_value) = self.visible_extents(start, w);

        // Java drawPlot: grid geometry (single plot, allPlotsSameUnits)
        let maxy = ((rect.height() - 1.0) / 2.0) as i32; // (h-1)/2 integer div
        let mut grid_max = self.scale[units];
        let mut mx = grid_max;
        let mut mn = 0.0;
        if self.max_scale {
            mx = max_value;
            mn = min_value;
        } else if self.show_negative || min_value < (mx + mn) * 0.5 - (mx - mn) * 0.55 {
            mn = -grid_max;
            self.show_negative = true;
        }
        let grid_mid = (mx + mn) * 0.5;
        grid_max = (mx - mn) * 0.55;
        let grid_mult = maxy as f64 / grid_max;

        // Java drawPlot: gridlines (drawn once, drawGridLines=false after)
        let minor_div = Color32::from_rgb(0x40, 0x40, 0x40);
        let major_div = Color32::from_rgb(0xA0, 0xA0, 0xA0);
        // horizontal gridlines
        let mut grid_step_y = 1e-8f64;
        let mut mp = 0usize;
        while grid_step_y < 20.0 * grid_max / maxy as f64 {
            grid_step_y *= Self::multa(mp);
            mp += 1;
        }
        for ll in -100i32..=100 {
            if ll != 0 && grid_step_y == 0.0 {
                continue;
            }
            let yl = maxy - ((ll as f64 * grid_step_y - grid_mid) * grid_mult) as i32;
            if yl < 0 || yl >= rect.height() as i32 - 1 {
                continue;
            }
            let col = if ll == 0 { major_div } else { minor_div };
            painter.line_segment(
                [
                    Pos2::new(rect.min.x, rect.min.y + yl as f32),
                    Pos2::new(rect.max.x - 1.0, rect.min.y + yl as f32),
                ],
                Stroke::new(1.0_f32, col),
            );
        }
        // vertical (time) gridlines
        let ts = sim.max_time_step * self.speed as f64;
        let mut gsx = 1e-15f64;
        let mut mp = 0usize;
        while gsx < ts * 20.0 {
            gsx *= Self::multa(mp);
            mp += 1;
        }
        let grid_step_x = gsx;
        let tstart = sim.cx.t - sim.max_time_step * self.speed as f64 * rect.width() as f64;
        let tx = sim.cx.t - (sim.cx.t % grid_step_x);
        for ll in 0i32.. {
            let tl = tx - grid_step_x * ll as f64;
            let gx = ((tl - tstart) / ts) as i32;
            if gx < 0 {
                break;
            }
            if gx >= rect.width() as i32 {
                continue;
            }
            if tl < 0.0 {
                continue;
            }
            let col = if ((tl + grid_step_x / 4.0) % (grid_step_x * 10.0)) < grid_step_x {
                major_div
            } else {
                minor_div
            };
            painter.line_segment(
                [
                    Pos2::new(rect.min.x + gx as f32, rect.min.y),
                    Pos2::new(rect.min.x + gx as f32, rect.max.y - 1.0),
                ],
                Stroke::new(1.0_f32, col),
            );
        }

        // Java drawPlot: min/max bars with horizontal-run merging
        let color = unit_color(units);
        let stroke = Stroke::new(1.0_f32, color);
        let mut min_range_lo = -10 - (grid_mid * grid_mult) as i32;
        let mut min_range_hi = 10 - (grid_mid * grid_mult) as i32;
        let mut ox = -1i32;
        let mut oy = 0i32;
        for i in 0..w {
            let ip = (i + start) & (self.plot.count - 1);
            let minvy = (grid_mult * (self.plot.min_values[ip] - grid_mid)) as i32;
            let maxvy = (grid_mult * (self.plot.max_values[ip] - grid_mid)) as i32;
            if minvy <= maxy {
                if minvy < min_range_lo || maxvy > min_range_hi {
                    self.reduce_range[units] = false;
                    min_range_lo = -1000;
                    min_range_hi = 1000;
                }
                if ox != -1 {
                    if minvy == oy && maxvy == oy {
                        continue;
                    }
                    painter.line_segment(
                        [
                            Pos2::new(rect.min.x + ox as f32, rect.min.y + (maxy - oy) as f32),
                            Pos2::new(
                                rect.min.x + (i as i32 - 1) as f32,
                                rect.min.y + (maxy - oy) as f32,
                            ),
                        ],
                        stroke,
                    );
                    ox = -1;
                    oy = 0;
                }
                if minvy == maxvy {
                    ox = i as i32;
                    oy = minvy;
                    continue;
                }
                painter.line_segment(
                    [
                        Pos2::new(rect.min.x + i as f32, rect.min.y + (maxy - minvy) as f32),
                        Pos2::new(
                            rect.min.x + i as f32,
                            rect.min.y + (maxy - maxvy - 1) as f32,
                        ),
                    ],
                    stroke,
                );
            }
        }
        if ox != -1 {
            painter.line_segment(
                [
                    Pos2::new(rect.min.x + ox as f32, rect.min.y + (maxy - oy) as f32),
                    Pos2::new(
                        rect.min.x + (w as i32 - 1) as f32,
                        rect.min.y + (maxy - oy) as f32,
                    ),
                ],
                stroke,
            );
        }

        // Java draw(): shrink per-units scales when nothing exceeded the range
        if self.plot.ptr > 5 {
            for u in 0..4 {
                if self.scale[u] > 1e-4 && self.reduce_range[u] {
                    self.scale[u] /= 2.0;
                }
            }
        }
    }

    // Java Scope.drawFFT: linear magnitude spectrum, red
    fn draw_fft(&mut self, ui: &mut egui::Ui, sim: &Simulator, rect: Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::BLACK);
        let n = self.plot.count;
        if n < 2 || rect.width() < 4.0 {
            return;
        }
        // Java: real[i] = .5*(maxV[ii]+minV[ii]) with ii=(ptr-i+n)&(n-1)
        let mut re = vec![0.0f64; n];
        let mut im = vec![0.0f64; n];
        for i in 0..n {
            let ii = (self.plot.ptr + n - i) & (n - 1);
            re[i] = 0.5 * (self.plot.max_values[ii] + self.plot.min_values[ii]);
        }
        fft(&mut re, &mut im);
        // Java FFT.magnitude divides by size
        let mag = |i: usize| (re[i] * re[i] + im[i] * im[i]).sqrt() / n as f64;
        let mut max_m = 1e-8f64;
        for i in 0..n / 2 {
            max_m = max_m.max(mag(i));
        }
        // Java drawFFTVerticalGridLines
        let divs = 20;
        let max_freq = 1.0 / (sim.max_time_step * self.speed as f64 * divs as f64 * 2.0);
        let dark_red = Color32::from_rgb(0x88, 0, 0);
        let red = Color32::from_rgb(0xFF, 0, 0);
        let mut prev_end = 0i32;
        for i in 0..divs {
            let x = rect.width() as i32 * i / divs;
            if x < prev_end {
                continue;
            }
            let freq = (i as f64 * max_freq).round();
            let s = format!("{}Hz", freq as i64);
            let s_width = (s.len() as i32) * 7; // rough measureText
            prev_end = x + s_width + 4;
            if i > 0 {
                painter.line_segment(
                    [
                        Pos2::new(rect.min.x + x as f32, rect.min.y),
                        Pos2::new(rect.min.x + x as f32, rect.max.y - 1.0),
                    ],
                    Stroke::new(1.0_f32, dark_red),
                );
            }
            painter.text(
                Pos2::new(rect.min.x + x as f32 + 2.0, rect.max.y),
                egui::Align2::LEFT_BOTTOM,
                s,
                egui::FontId::monospace(10.0),
                red,
            );
        }
        // linear spectrum (Java logSpectrum defaults to false)
        let y = (rect.height() - 1.0) as i32 - 12;
        let mut prev_x = 0i32;
        let mut prev_h = 0i32;
        let stroke = Stroke::new(1.0_f32, red);
        for i in 0..n / 2 {
            let x = (2 * i * rect.width() as usize / n) as i32; // Java int math
            let m = mag(i);
            let h = (m * y as f64 / max_m) as i32;
            if x != prev_x {
                painter.line_segment(
                    [
                        Pos2::new(rect.min.x + prev_x as f32, rect.min.y + (y - prev_h) as f32),
                        Pos2::new(rect.min.x + x as f32, rect.min.y + (y - h) as f32),
                    ],
                    stroke,
                );
            }
            prev_h = h;
            prev_x = x;
        }
        let title = format!("{} (FFT)", self.title(sim));
        painter.text(
            Pos2::new(rect.min.x + 4.0, rect.min.y + 3.0),
            egui::Align2::LEFT_TOP,
            &title,
            egui::FontId::monospace(11.0),
            Color32::LIGHT_GRAY,
        );
    }

    fn draw_xy(&mut self, ui: &mut egui::Ui, sim: &Simulator, rect: Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::BLACK);
        let n = self.plot.count.min(self.xy_plot.count);
        if n == 0 || rect.width() < 4.0 {
            return;
        }
        let title = format!("{} vs {}", self.title(sim), "X");
        painter.text(
            Pos2::new(rect.min.x + 4.0, rect.min.y + 3.0),
            egui::Align2::LEFT_TOP,
            &title,
            egui::FontId::monospace(11.0),
            Color32::LIGHT_GRAY,
        );
        let c = rect.center();
        painter.line_segment(
            [Pos2::new(rect.min.x, c.y), Pos2::new(rect.max.x, c.y)],
            Stroke::new(1.0_f32, Color32::DARK_GRAY),
        );
        painter.line_segment(
            [Pos2::new(c.x, rect.min.y), Pos2::new(c.x, rect.max.y)],
            Stroke::new(1.0_f32, Color32::DARK_GRAY),
        );
        // Java draw2d timeStep mapping: x = w*(1+xa)*.499, y = h*(1-ya)*.499
        let mut points = Vec::with_capacity(n);
        for i in 0..n {
            let ip = (i + self.plot.start_index(n)) & (self.plot.count - 1);
            let xp = (i + self.xy_plot.start_index(n)) & (self.xy_plot.count - 1);
            let yv = 0.5 * (self.plot.max_values[ip] + self.plot.min_values[ip]);
            let xv = 0.5 * (self.xy_plot.max_values[xp] + self.xy_plot.min_values[xp]);
            let xa = xv / self.scale_x.max(1e-9);
            let ya = yv / self.scale_y.max(1e-9);
            let x = (rect.width() as f64 * (1.0 + xa) * 0.499) as f32;
            let y = (rect.height() as f64 * (1.0 - ya) * 0.499) as f32;
            points.push(Pos2::new(rect.min.x + x, rect.min.y + y));
        }
        painter.add(egui::Shape::line(
            points,
            Stroke::new(1.0_f32, Color32::from_rgb(0, 255, 0)),
        ));
    }

    // Small icon buttons overlaid on the card's top-right corner: gear opens
    // the Properties dialog, × removes the scope. No separate header row,
    // so the waveform gets the full card height.
    pub fn header_buttons(&mut self, ui: &mut egui::Ui, rect: Rect) -> Option<ScopeCmd> {
        let mut cmd = None;
        let btn = egui::vec2(18.0, 16.0);
        let gear = Rect::from_min_size(Pos2::new(rect.max.x - 41.0, rect.min.y + 2.0), btn);
        let close = Rect::from_min_size(Pos2::new(rect.max.x - 21.0, rect.min.y + 2.0), btn);
        if ui.put(gear, egui::Button::new("⚙").small()).clicked() {
            self.settings_open = true;
        }
        if ui.put(close, egui::Button::new("×").small()).clicked() {
            cmd = Some(ScopeCmd::Remove);
        }
        cmd
    }

    // Java ScopePropertiesDialog, subset matching our single-plot model.
    pub fn settings_window(
        &mut self,
        ctx: &egui::Context,
        sim: &Simulator,
        loc: &crate::locale::Locale,
    ) {
        let mut open = true;
        let mut close_clicked = false;
        egui::Window::new(loc.tr("Scope Properties"))
            .open(&mut open)
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.label(self.title(sim));
                ui.separator();
                // Java "Vertical Scale": Auto / Auto (Max Scale) / Manual
                ui.label(loc.tr("Vertical Scale"));
                ui.horizontal(|ui| {
                    if ui.radio(!self.max_scale, loc.tr("Auto")).clicked() {
                        self.max_scale = false;
                    }
                    if ui.radio(self.max_scale, loc.tr("Auto (Max Scale)")).clicked() {
                        self.max_scale = true;
                    }
                });
                ui.separator();
                // Java "Horizontal Scale": time per division
                ui.label(loc.tr("Horizontal Scale"));
                ui.add(egui::Slider::new(&mut self.speed, 1..=1024).text(loc.tr("speed")));
                ui.separator();
                // Java "Plots" section (single value at a time in this port)
                ui.label(loc.tr("Plots"));
                if ui.radio(self.value == VAL_VOLTAGE, loc.tr("Show Voltage")).clicked() {
                    self.value = VAL_VOLTAGE;
                }
                if ui.radio(self.value == VAL_CURRENT, loc.tr("Show Current")).clicked() {
                    self.value = VAL_CURRENT;
                }
                if ui.radio(self.value == VAL_POWER, loc.tr("Show Power Consumed")).clicked() {
                    self.value = VAL_POWER;
                }
                ui.checkbox(&mut self.fft, loc.tr("Show Spectrum"));
                ui.separator();
                // Java "X-Y Plots" section
                ui.label(loc.tr("X-Y Plots"));
                let xy_on = self.xy_elm.is_some();
                let mut new_xy_on = xy_on;
                if ui.checkbox(&mut new_xy_on, loc.tr("Plot X/Y")).changed() {
                    if new_xy_on && !xy_on {
                        self.xy_elm = Some(self.elm);
                    } else if !new_xy_on {
                        self.xy_elm = None;
                    }
                }
                if self.xy_elm.is_some() {
                    let mut pick: usize = self
                        .xy_elm
                        .unwrap_or(0)
                        .min(sim.elms.len().saturating_sub(1));
                    egui::ComboBox::from_id_salt(format!("scopexy_dlg{}", self.elm))
                        .selected_text(format!("x: elm {}", pick))
                        .show_ui(ui, |ui| {
                            for i in 0..sim.elms.len() {
                                if sim.elms[i].can_view_in_scope()
                                    && ui
                                        .selectable_label(pick == i, format!("elm {}", i))
                                        .clicked()
                                {
                                    pick = i;
                                }
                            }
                        });
                    self.xy_elm = Some(pick);
                }
                ui.separator();
                if ui.button(loc.tr("Close")).clicked() {
                    close_clicked = true;
                }
            });
        if !open || close_clicked {
            self.settings_open = false;
        }
    }
}

// Java Scope flag bits (Scope.java getFlags/setFlags/dump/undump)
const FLAG_YELM: i32 = 32;
const FLAG_PLOT2D: i32 = 64;
const FLAG_XY: i32 = 128;
const FLAG_SHOW_FFT: i32 = 1024;
const FLAG_IVALUE: i32 = 2048;
const FLAG_PLOTS: i32 = 4096;
const FLAG_PERPLOTFLAGS: i32 = 1 << 18;
const FLAG_PERPLOT_MAN_SCALE: i32 = 1 << 19;

// Java VAL_POWER_OLD: old dumps used 1 for power, which collides with
// transistor VAL_IB; Scope.undump converts it except for transistors.
const VAL_POWER_OLD: usize = 1;

impl Scope {
    // Java Scope.dump(): new-style line "o elm speed value flags scaleV
    // scaleA position sz ...".  X-Y mode dumps two plots (plot 0 = X).
    pub fn dump_line(&self) -> Option<String> {
        let mut flags = FLAG_PLOTS | FLAG_PERPLOTFLAGS;
        if self.fft {
            flags |= FLAG_SHOW_FFT;
        }
        match self.xy_elm {
            Some(xe) => {
                flags |= FLAG_PLOT2D | FLAG_XY;
                Some(format!(
                    "o {} {} {} {} 0.5 1.0 0 2 0 0 {} {}",
                    xe, self.speed, self.xy_value, flags, self.elm, self.value
                ))
            }
            None => Some(format!(
                "o {} {} {} {} 0.5 1.0 0 1 0",
                self.elm, self.speed, self.value, flags
            )),
        }
    }

    // Java Scope.undump(): accepts both new-style (FLAG_PLOTS) and
    // old-style scope lines.
    pub fn from_o_line(line: &str, sim: &Simulator) -> Option<Scope> {
        use circuit_core::dump::Toks;
        let mut toks = Toks::new(line);
        if toks.next_str()? != "o" {
            return None;
        }
        let e = toks.next_i32()?;
        if e < 0 || e as usize >= sim.elms.len() {
            return None;
        }
        let e = e as usize;
        let speed = toks.next_i32().unwrap_or(64).max(1) as usize;
        let mut value = toks.next_i32().unwrap_or(0) as usize;
        // Java: old dumps used 1 for power, which collides with VAL_IB
        if !is_transistor_like(&sim.elms[e]) && value == VAL_POWER_OLD {
            value = VAL_POWER;
        }
        let flags = import_dec_or_hex(toks.next_str()?)?;
        toks.next_f64()?; // scaleV
        toks.next_f64()?; // scaleA
        let mut scope = Scope::new(e);
        scope.speed = speed;
        if (flags & FLAG_PLOTS) != 0 {
            // new-style dump
            toks.next_i32()?; // position
            let sz = toks.next_i32().unwrap_or(1);
            let has_plot_flags = (flags & FLAG_PERPLOTFLAGS) != 0;
            let has_man_scale = (flags & FLAG_PERPLOT_MAN_SCALE) != 0;
            let mut plots: Vec<(usize, usize)> = Vec::new();
            for i in 0..sz {
                if has_plot_flags {
                    let t = toks.next_str()?;
                    let _ = i32::from_str_radix(t, 16); // plot flags, unused
                }
                if i == 0 {
                    plots.push((e, value));
                } else {
                    let ne = toks.next_i32()?;
                    let val = toks.next_i32()?;
                    if ne < 0 || ne as usize >= sim.elms.len() {
                        return None;
                    }
                    plots.push((ne as usize, val as usize));
                }
                // extra scale/man-scale fields we don't use
                if has_man_scale {
                    toks.next_f64()?;
                    toks.next_i32()?;
                }
            }
            if plots.len() >= 2 && (flags & (FLAG_PLOT2D | FLAG_XY)) != 0 {
                // plot 0 is the X source, plot 1 the Y source
                scope.elm = plots[1].0;
                scope.value = plots[1].1;
                scope.xy_elm = Some(plots[0].0);
                scope.xy_value = plots[0].1;
            } else {
                scope.elm = plots[0].0;
                scope.value = plots[0].1;
            }
        } else {
            // old-style dump
            toks.next_i32()?; // position
            let plot2d = (flags & FLAG_PLOT2D) != 0;
            let mut y_elm: Option<usize> = None;
            if (flags & FLAG_YELM) != 0 {
                let ye = toks.next_i32()?;
                if ye >= 0 && (ye as usize) < sim.elms.len() && plot2d {
                    y_elm = Some(ye as usize);
                }
            }
            let mut ivalue = 0usize;
            if (flags & FLAG_IVALUE) != 0 {
                ivalue = toks.next_i32().unwrap_or(0) as usize;
            }
            if let Some(ye) = y_elm {
                // Java setValues: plots[0] = ce(value) is X, plots[1] = yElm
                scope.xy_elm = Some(e);
                scope.xy_value = value;
                scope.elm = ye;
                scope.value = 0;
            } else if ivalue > 0 {
                // two plots of the same elm; keep the primary value only
                scope.value = value;
            }
        }
        scope.fft = (flags & FLAG_SHOW_FFT) != 0;
        Some(scope)
    }
}

// Java importDecOrHex: "x4000" style hex or plain decimal
fn import_dec_or_hex(s: &str) -> Option<i32> {
    if let Some(h) = s.strip_prefix('x') {
        i32::from_str_radix(h, 16).ok()
    } else {
        s.parse().ok()
    }
}

fn is_transistor_like(elm: &Box<dyn circuit_core::elm::CircuitElm>) -> bool {
    use circuit_core::elm::ElmKind::*;
    matches!(
        elm.kind(),
        NTransistor | PTransistor | NDarlington | PDarlington
    )
}

// iterative radix-2 FFT in place (n must be a power of two)
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    if n <= 1 {
        return;
    }
    // bit reversal
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        let half = len / 2;
        let mut i = 0usize;
        while i < n {
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for k in 0..half {
                let (ar, ai) = (re[i + k], im[i + k]);
                let br = re[i + k + half] * cr - im[i + k + half] * ci;
                let bi = re[i + k + half] * ci + im[i + k + half] * cr;
                re[i + k] = ar + br;
                im[i + k] = ai + bi;
                re[i + k + half] = ar - br;
                im[i + k + half] = ai - bi;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
            i += len;
        }
        len *= 2;
    }
}

pub enum ScopeCmd {
    Remove,
}
