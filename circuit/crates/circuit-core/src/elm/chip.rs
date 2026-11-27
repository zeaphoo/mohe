//! ChipElm shared base for digital chips, port of ChipElm.java.
//! Concrete chips embed `ChipElm` + `ElmBase` and delegate shared behavior
//! (geometry, pin stamps, output driving, chip drawing) to these helpers.

use super::{draw_thick_circle, draw_thick_line, draw_thick_polygon, EditInfo, EditValue};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::dump::{fmt_f64, Toks};
use crate::geom::{Grid, Pt};
use crate::unitfmt::get_voltage_text;

pub const SIDE_N: i32 = 0;
pub const SIDE_S: i32 = 1;
pub const SIDE_W: i32 = 2;
pub const SIDE_E: i32 = 3;

pub const FLAG_SMALL: u32 = 1;
pub const FLAG_FLIP_X: u32 = 1024;
pub const FLAG_FLIP_Y: u32 = 2048;

#[derive(Clone)]
pub struct ChipPin {
    pub post: Pt,
    pub stub: Pt,
    pub textloc: Pt,
    pub pos: i32,
    pub side: i32,
    pub volt_source: usize,
    pub bubble_x: i32,
    pub bubble_y: i32,
    pub text: String,
    pub line_over: bool,
    pub bubble: bool,
    pub clock: bool,
    pub output: bool,
    pub value: bool,
    pub state: bool,
    pub selected: bool,
    pub curcount: f64,
    pub current: f64,
}

impl ChipPin {
    pub fn new(pos: i32, side: i32, text: &str) -> Self {
        ChipPin {
            post: Pt::new(0, 0),
            stub: Pt::new(0, 0),
            textloc: Pt::new(0, 0),
            pos,
            side,
            volt_source: 0,
            bubble_x: 0,
            bubble_y: 0,
            text: text.to_string(),
            line_over: false,
            bubble: false,
            clock: false,
            output: false,
            value: false,
            state: false,
            selected: false,
            curcount: 0.0,
            current: 0.0,
        }
    }

    // Java Pin.fixName (used by custom composite chips)
    pub fn fix_name(&mut self) {
        if let Some(rest) = self.text.strip_prefix('/') {
            self.text = rest.to_string();
            self.line_over = true;
        }
        if self.text.eq_ignore_ascii_case("clk") {
            self.text = String::new();
            self.clock = true;
        }
    }

    // convert position, side to a grid position so we can detect overlaps
    pub fn to_grid(&self, p: i32, s: i32, size_x: i32, size_y: i32) -> i32 {
        if s == SIDE_N {
            p
        } else if s == SIDE_S {
            p + size_x * (size_y - 1)
        } else if s == SIDE_W {
            p * size_x
        } else if s == SIDE_E {
            p * size_x + size_x - 1
        } else {
            -1
        }
    }

    pub fn overlaps(&self, p: i32, s: i32, size_x: i32, size_y: i32) -> bool {
        let g = self.to_grid(p, s, size_x, size_y);
        if g == -1 {
            return true;
        }
        self.to_grid(self.pos, self.side, size_x, size_y) == g
    }
}

pub struct ChipElm {
    pub csize: i32,
    pub cspc: i32,
    pub cspc2: i32,
    pub bits: i32,
    pub size_x: i32,
    pub size_y: i32,
    pub last_clock: bool,
    pub rect_points: [Pt; 4],
    pub clock_points: Option<[Pt; 3]>,
    pub pins: Vec<ChipPin>,
}

impl ChipElm {
    pub fn new() -> Self {
        ChipElm {
            csize: 0,
            cspc: 0,
            cspc2: 0,
            bits: 0,
            size_x: 0,
            size_y: 0,
            last_clock: false,
            rect_points: [Pt::new(0, 0); 4],
            clock_points: None,
            pins: Vec::new(),
        }
    }

    // Java setSize
    pub fn set_size(&mut self, s: i32) {
        self.csize = s;
        self.cspc = 8 * s;
        self.cspc2 = self.cspc * 2;
    }

    // keep FLAG_SMALL in flags in sync (Java ChipElm.setSize)
    pub fn sync_small_flag(&self, flags: &mut u32) {
        *flags &= !FLAG_SMALL;
        if self.csize == 1 {
            *flags |= FLAG_SMALL;
        }
    }

    // port of ChipElm.setPoints. Java also bumps size to 2 when the element
    // is being dragged wide; the drag state is not available here (matches
    // the gate.rs port).
    pub fn set_points(&mut self, b: &mut crate::elm::ElmBase) {
        self.clock_points = None;
        let x0 = b.x + self.cspc2;
        let y0 = b.y;
        let xr = x0 - self.cspc;
        let yr = y0 - self.cspc;
        let xs = self.size_x * self.cspc2;
        let ys = self.size_y * self.cspc2;
        self.rect_points = [
            Pt::new(xr, yr),
            Pt::new(xr + xs, yr),
            Pt::new(xr + xs, yr + ys),
            Pt::new(xr, yr + ys),
        ];
        b.set_bbox(xr, yr, xr + xs, yr + ys);
        for i in 0..self.pins.len() {
            let (dx, dy, dax, day, sx, sy) = match self.pins[i].side {
                SIDE_N => (1, 0, 0, -1, 0, 0),
                SIDE_S => (1, 0, 0, 1, 0, ys - self.cspc2),
                SIDE_W => (0, 1, -1, 0, 0, 0),
                SIDE_E => (0, 1, 1, 0, xs - self.cspc2, 0),
                _ => (0, 0, 0, 0, 0, 0),
            };
            self.set_pin_point(i, x0, y0, dx, dy, dax, day, sx, sy, b.flags);
        }
    }

    // port of Pin.setPoint (inner class accessing chip fields)
    pub fn set_pin_point(
        &mut self,
        i: usize,
        px: i32,
        py: i32,
        mut dx: i32,
        mut dy: i32,
        mut dax: i32,
        mut day: i32,
        mut sx: i32,
        mut sy: i32,
        flags: u32,
    ) {
        let mut px = px;
        let mut py = py;
        if flags & FLAG_FLIP_X != 0 {
            dx = -dx;
            dax = -dax;
            px += self.cspc2 * (self.size_x - 1);
            sx = -sx;
        }
        if flags & FLAG_FLIP_Y != 0 {
            dy = -dy;
            day = -day;
            py += self.cspc2 * (self.size_y - 1);
            sy = -sy;
        }
        let pos = self.pins[i].pos;
        let xa = px + self.cspc2 * dx * pos + sx;
        let ya = py + self.cspc2 * dy * pos + sy;
        let p = &mut self.pins[i];
        p.post = Pt::new(xa + dax * self.cspc2, ya + day * self.cspc2);
        p.stub = Pt::new(xa + dax * self.cspc, ya + day * self.cspc);
        p.textloc = Pt::new(xa, ya);
        if p.bubble {
            p.bubble_x = xa + dax * 10 * self.csize;
            p.bubble_y = ya + day * 10 * self.csize;
        }
        if p.clock {
            self.clock_points = Some([
                Pt::new(
                    xa + dax * self.cspc - dx * self.cspc / 2,
                    ya + day * self.cspc - dy * self.cspc / 2,
                ),
                Pt::new(xa, ya),
                Pt::new(
                    xa + dax * self.cspc + dx * self.cspc / 2,
                    ya + day * self.cspc + dy * self.cspc / 2,
                ),
            ]);
        }
    }

    // see if we can move pin to position xp, yp (Java getPinPos)
    pub fn get_pin_pos(
        &self,
        b: &crate::elm::ElmBase,
        xp: i32,
        yp: i32,
        pin: usize,
    ) -> Option<(i32, i32)> {
        let x0 = b.x + self.cspc2;
        let xr = x0 - self.cspc;
        let yr = b.y - self.cspc;
        let xd = (xp - xr) as f64 / self.cspc2 as f64 - 0.5;
        let yd = (yp - yr) as f64 / self.cspc2 as f64 - 0.5;
        let (pos, side) = if xd < 0.25 && yd > 0.0 && yd < (self.size_y - 1) as f64 {
            ((yd.round() as i32).max(0), SIDE_W)
        } else if xd > self.size_x as f64 - 0.75 {
            ((yd.round() as i32).min(self.size_y - 1), SIDE_E)
        } else if yd < 0.25 {
            ((xd.round() as i32).max(0), SIDE_N)
        } else if yd > self.size_y as f64 - 0.75 {
            ((xd.round() as i32).min(self.size_x - 1), SIDE_S)
        } else {
            return None;
        };
        if pos < 0 {
            return None;
        }
        if (side == SIDE_N || side == SIDE_S) && pos >= self.size_x {
            return None;
        }
        if (side == SIDE_W || side == SIDE_E) && pos >= self.size_y {
            return None;
        }
        for (i, p) in self.pins.iter().enumerate() {
            if i == pin {
                continue;
            }
            if p.overlaps(pos, side, self.size_x, self.size_y) {
                return None;
            }
        }
        Some((pos, side))
    }

    pub fn get_post(&self, n: usize) -> Pt {
        self.pins[n].post
    }

    // Java ChipElm.setVoltageSource: j'th output gets vs
    pub fn set_voltage_source(&mut self, j: usize, vs: usize) {
        let mut j = j as i32;
        for p in self.pins.iter_mut() {
            if p.output {
                if j == 0 {
                    p.volt_source = vs;
                    return;
                }
                j -= 1;
            }
        }
    }

    // Java ChipElm.stamp: one voltage source per output pin (ground referenced)
    pub fn stamp(&self, cx: &mut Cx, nodes: &[usize]) {
        for (i, p) in self.pins.iter().enumerate() {
            if p.output {
                cx.stamp_voltage_source_var(0, nodes[i], p.volt_source);
            }
        }
    }

    // Java ChipElm.doStep first half: sample input pin values
    pub fn update_input_values(&mut self, volts: &[f64]) {
        for (i, p) in self.pins.iter_mut().enumerate() {
            if !p.output {
                p.value = volts[i] > 2.5;
            }
        }
    }

    // Java ChipElm.doStep second half: drive output pins
    pub fn write_outputs(&self, cx: &mut Cx, nodes: &[usize]) {
        for (i, p) in self.pins.iter().enumerate() {
            if p.output {
                cx.update_voltage_source(
                    0,
                    nodes[i],
                    p.volt_source,
                    if p.value { 5.0 } else { 0.0 },
                );
            }
        }
    }

    // Java ChipElm.reset
    pub fn reset(&mut self, volts: &mut [f64]) {
        for (i, p) in self.pins.iter_mut().enumerate() {
            p.value = false;
            p.curcount = 0.0;
            if i < volts.len() {
                volts[i] = 0.0;
            }
        }
        self.last_clock = false;
    }

    // Java ChipElm.dump: bits (if needsBits) + voltages of state pins
    pub fn dump_chip(&self, volts: &[f64], needs_bits: bool) -> String {
        let mut s = String::new();
        if needs_bits {
            s.push_str(&format!("{}", self.bits));
        }
        for (i, p) in self.pins.iter().enumerate() {
            if p.state {
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str(&fmt_f64(volts[i]));
            }
        }
        s
    }

    // Java ChipElm undump ctor loop: read voltages of state pins
    pub fn read_state_volts(&mut self, volts: &mut [f64], toks: &mut Toks) {
        for i in 0..self.pins.len() {
            if self.pins[i].state {
                let v = toks.next_f64().unwrap_or(0.0);
                if i < volts.len() {
                    volts[i] = v;
                }
                self.pins[i].value = v > 2.5;
            }
        }
    }

    // Java ChipElm.setCurrent
    pub fn set_current(&mut self, vn: usize, c: f64) {
        for p in self.pins.iter_mut() {
            if p.output && p.volt_source == vn {
                p.current = c;
            }
        }
    }

    // Java ChipElm.getInfo
    pub fn get_info(&self, name: &str, volts: &[f64], arr: &mut Vec<String>) {
        arr.push(name.to_string());
        let mut a = 1usize;
        for i in 0..self.pins.len() {
            while arr.len() <= a {
                arr.push(String::new());
            }
            if !arr[a].is_empty() {
                arr[a].push_str("; ");
            }
            let p = &self.pins[i];
            let mut t = p.text.clone();
            if p.line_over {
                t.push('\'');
            }
            if p.clock {
                t = "Clk".to_string();
            }
            arr[a].push_str(&format!("{} = {}", t, get_voltage_text(volts[i])));
            if i % 2 == 1 {
                a += 1;
            }
        }
    }

    // Java ChipElm.drawChip; draw_posts is called by the concrete element
    pub fn draw_chip(&mut self, g: &mut DrawCtx, volts: &[f64], highlight: bool) {
        let n = self.pins.len();
        for i in 0..n {
            chip_set_voltage_color(g, volts[i], highlight);
            let (a, b) = (self.pins[i].post, self.pins[i].stub);
            draw_thick_line(g, a, b);
            let cc = chip_update_dot_count(g, self.pins[i].current, self.pins[i].curcount);
            self.pins[i].curcount = cc;
            chip_draw_dots(g, b, a, cc);
            if self.pins[i].bubble {
                let (bx, by) = (self.pins[i].bubble_x, self.pins[i].bubble_y);
                g.g.set_color(if g.printable { Color::WHITE } else { Color::BLACK });
                draw_thick_circle(g, bx, by, 1.0);
                g.g.set_color(g.light_gray_color());
                draw_thick_circle(g, bx, by, 3.0);
            }
            g.g.set_color(if self.pins[i].selected {
                Color::CYAN
            } else {
                g.white_color()
            });
            let text = self.pins[i].text.clone();
            let (tx, ty) = (self.pins[i].textloc.x, self.pins[i].textloc.y);
            let line_over = self.pins[i].line_over;
            let limit = (10 * self.csize) as f64;
            let mut fsz = limit;
            loop {
                let sw = g.g.text_width(&text, fsz);
                // scale font down if it's too big
                if sw > limit {
                    fsz -= 2.0;
                    continue;
                }
                g.g.text(&text, tx as f64 - sw / 2.0, ty as f64 + fsz / 2.0, fsz);
                if line_over {
                    let ya = ty - (fsz / 2.0) as i32;
                    g.g.line(tx - (sw / 2.0) as i32, ya, tx + (sw / 2.0) as i32, ya);
                }
                break;
            }
        }
        g.g.set_color(if highlight {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        draw_thick_polygon(g, &self.rect_points);
        if let Some(cp) = self.clock_points {
            // Java Graphics.drawPolyline closes the path
            g.g.polyline(&cp);
        }
    }
}

// Java ChipElm.drag: chip is dragged horizontally only, rightward
pub fn chip_drag(b: &mut crate::elm::ElmBase, xx: i32, yy: i32, grid: &Grid) {
    let yy = grid.snap(yy);
    // Java rewrites the locals xx/yy here too, but they are never read back
    if xx >= b.x {
        b.y = yy;
        b.y2 = yy;
        b.x2 = grid.snap(xx);
    }
}

// Java ChipElm.getEditInfo entries 0/1
pub fn flip_edit_info(n: usize, flags: u32) -> Option<EditInfo> {
    if n == 0 {
        Some(EditInfo::checkbox("Flip X", flags & FLAG_FLIP_X != 0))
    } else if n == 1 {
        Some(EditInfo::checkbox("Flip Y", flags & FLAG_FLIP_Y != 0))
    } else {
        None
    }
}

// Java ChipElm.setEditValue entries 0/1; returns true if handled
pub fn apply_flip(flags: &mut u32, n: usize, v: &EditValue) -> bool {
    if n != 0 && n != 1 {
        return false;
    }
    if let EditValue::Bool(bv) = v {
        let mask = if n == 0 { FLAG_FLIP_X } else { FLAG_FLIP_Y };
        if *bv {
            *flags |= mask;
        } else {
            *flags &= !mask;
        }
    }
    true
}

// ports of CircuitElm helpers used by draw_chip without an element reference
fn chip_set_voltage_color(g: &mut DrawCtx, volts: f64, highlight: bool) {
    if highlight {
        g.g.set_color(Color::CYAN);
        return;
    }
    if !g.show_volts {
        g.g.set_color(g.white_color());
        return;
    }
    let mut c = ((volts + g.voltage_range) * 31.0 / (g.voltage_range * 2.0)) as i32;
    if c < 0 {
        c = 0;
    }
    if c >= 32 {
        c = 31;
    }
    g.g.set_color(g.color_scale[c as usize]);
}

fn chip_update_dot_count(g: &DrawCtx, cur: f64, cc: f64) -> f64 {
    if !g.sim_running {
        return cc;
    }
    let mut cadd = cur * g.current_mult;
    cadd %= 8.0;
    cc + cadd
}

fn chip_draw_dots(g: &mut DrawCtx, pa: Pt, pb: Pt, mut pos: f64) {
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
