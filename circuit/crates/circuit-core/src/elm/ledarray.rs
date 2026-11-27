//! LED array element, port of LEDArrayElm.java.

use super::chip::{chip_drag, flip_edit_info, apply_flip, ChipElm, ChipPin, FLAG_SMALL, SIDE_S, SIDE_W};
use super::diode::Diode;
use super::models::{DiodeModel, ModelRegistry};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct LedArrayElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    model: DiodeModel,
    diodes: Vec<Diode>,
    currents: Vec<f64>,
    brightness: Vec<f64>,
}

impl LedArrayElm {
    pub fn new(x: i32, y: i32, models: &mut ModelRegistry) -> Self {
        let mut chip = ChipElm::new();
        chip.set_size(2);
        let mut b = ElmBase::new(x, y, 0, 16);
        b.no_diagonal = true;
        let model = models.get_diode("default-led");
        let mut e = LedArrayElm {
            b,
            chip,
            model,
            diodes: Vec::new(),
            currents: Vec::new(),
            brightness: Vec::new(),
        };
        e.setup_pins();
        e.chip.sync_small_flag(&mut e.b.flags);
        e.set_points();
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
        models: &mut ModelRegistry,
    ) -> Self {
        let mut e = LedArrayElm::new(x, y, models);
        e.b = ElmBase::from_dump(x, y, x2, y2, f, 16);
        e.b.no_diagonal = true;
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.sync_small_flag(&mut e.b.flags);
        e.chip.size_x = toks.next_i32().unwrap_or(8);
        e.chip.size_y = toks.next_i32().unwrap_or(8);
        e.b.alloc_nodes((e.chip.size_x + e.chip.size_y) as usize);
        e.setup_pins();
        e.set_points();
        e
    }

    fn setup_pins(&mut self) {
        if self.chip.size_x == 0 || self.chip.size_y == 0 {
            self.chip.size_x = 8;
            self.chip.size_y = 8;
            self.b.alloc_nodes(16);
        }
        let sx = self.chip.size_x;
        let sy = self.chip.size_y;
        let mut pins = Vec::with_capacity((sx + sy) as usize);
        for i in 0..sx {
            pins.push(ChipPin::new(i, SIDE_S, ""));
        }
        for i in 0..sy {
            pins.push(ChipPin::new(i, SIDE_W, ""));
        }
        self.chip.pins = pins;
        self.brightness = vec![0.0; (sx * sy) as usize];
    }

    // Java setColor: 10mA current = max brightness, with persistence fade
    fn set_led_color(&mut self, g: &mut DrawCtx, p: usize) {
        if self.currents.is_empty() {
            g.g.set_color(Color::new(20, 0, 0));
            return;
        }
        let mut w = self.currents[p] / 0.01;
        if w > 0.0 {
            w = 255.0 * (1.0 + 0.2 * w.ln());
        }
        if w > 255.0 {
            w = 255.0;
        }
        if w < 20.0 {
            w = 20.0;
        }
        w = w.max(self.brightness[p]);
        self.brightness[p] = w * 0.99;
        g.g.set_color(Color::new(w as u8, 0, 0));
    }
}

impl CircuitElm for LedArrayElm {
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
        ElmKind::LedArray
    }
    fn dump_type(&self) -> u32 {
        405
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", self.chip.size_x, self.chip.size_y)
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        (self.chip.size_x + self.chip.size_y) as usize
    }
    fn voltage_source_count(&self) -> usize {
        0
    }
    // Java inherits ChipElm.getConnection() == false (returning true causes
    // strange behavior with unconnected pins)
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.chip.pins[n].current
    }
    fn set_current(&mut self, vn: usize, c: f64) {
        self.chip.set_current(vn, c);
    }

    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.b, xx, yy, grid);
        self.chip.set_points(&mut self.b);
    }

    fn set_points(&mut self) {
        self.chip.set_points(&mut self.b);
    }

    fn get_post(&self, n: usize) -> Pt {
        self.chip.get_post(n)
    }

    fn reset(&mut self) {
        self.chip.reset(&mut self.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let nodes = self.b.nodes.clone();
        self.chip.stamp(cx, &nodes);
        // create grid of diodes
        let sx = self.chip.size_x as usize;
        let sy = self.chip.size_y as usize;
        let model = self.model.clone();
        self.diodes = Vec::with_capacity(sx * sy);
        for i in 0..sx * sy {
            let mut d = Diode::new();
            d.setup(&model);
            d.stamp(cx, nodes[sx + i / sx], nodes[i % sx]);
            self.diodes.push(d);
        }
        self.currents = vec![0.0; sx * sy];
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let volts = self.b.volts.clone();
        self.chip.update_input_values(&volts);
        let nodes = self.b.nodes.clone();
        self.chip.write_outputs(cx, &nodes);
        let sx = self.chip.size_x as usize;
        let sy = self.chip.size_y as usize;
        let mut i = 0;
        for iy in 0..sy {
            for ix in 0..sx {
                let vd = volts[sx + iy] - volts[ix];
                self.diodes[i].do_step(cx, vd);
                i += 1;
            }
        }
    }

    fn calculate_current(&mut self) {
        if self.diodes.is_empty() {
            return;
        }
        let sx = self.chip.size_x as usize;
        let sy = self.chip.size_y as usize;
        for ix in 0..sx {
            self.chip.pins[ix].current = 0.0;
        }
        let volts = self.b.volts.clone();
        let mut i = 0;
        for iy in 0..sy {
            let mut cur = 0.0;
            for ix in 0..sx {
                let c = self.diodes[i].calculate_current(volts[sx + iy] - volts[ix]);
                self.currents[i] = c;
                cur += c;
                self.chip.pins[ix].current += c;
                i += 1;
            }
            self.chip.pins[iy + sx].current = -cur;
        }
    }

    fn step_finished(&mut self, cx: &mut Cx) {
        // stop for huge currents that make simulator act weird
        for c in &self.currents {
            if c.abs() > 1e12 {
                cx.stop("max current exceeded");
            }
        }
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let volts = self.b.volts.clone();
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &volts, hl);
        // Java ChipElm.drawChip draws posts before the LED ovals
        self.draw_posts(g);
        let sx = self.chip.size_x as usize;
        let sy = self.chip.size_y as usize;
        let cspc = self.chip.cspc;
        for ix in 0..sx {
            for iy in 0..sy {
                let i = ix + iy * sx;
                self.set_led_color(g, i);
                let px = self.chip.pins[ix].post.x - cspc / 2;
                let py = self.chip.pins[iy + sx].post.y - cspc / 2;
                g.g.fill_oval(px, py, cspc, cspc);
            }
        }
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push("LED array".to_string());
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::value("Grid Width", self.chip.size_x as f64))
        } else if n == 3 {
            Some(EditInfo::value("Grid Height", self.chip.size_y as f64))
        } else {
            flip_edit_info(n, self.b.flags)
        }
    }

    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match (n, v) {
            (2, EditValue::Num(x)) if *x >= 2.0 && *x <= 16.0 => {
                self.chip.size_x = *x as i32;
                self.b
                    .alloc_nodes((self.chip.size_x + self.chip.size_y) as usize);
                self.setup_pins();
                self.set_points();
            }
            (3, EditValue::Num(x)) if *x >= 2.0 && *x <= 16.0 => {
                self.chip.size_y = *x as i32;
                self.b
                    .alloc_nodes((self.chip.size_x + self.chip.size_y) as usize);
                self.setup_pins();
                self.set_points();
            }
            _ => {
                if apply_flip(&mut self.b.flags, n, v) {
                    self.set_points();
                }
            }
        }
        false
    }
}
