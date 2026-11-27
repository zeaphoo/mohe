//! SRAMElm, port of SRAMElm.java (dump type 413).

use std::any::Any;
use std::collections::BTreeMap;

use super::chip::{apply_flip, chip_drag, flip_edit_info, ChipElm, ChipPin, FLAG_SMALL, SIDE_E, SIDE_W};
use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::{Grid, Pt};

pub struct SRAMElm {
    pub b: ElmBase,
    pub chip: ChipElm,
    pub address_bits: i32,
    pub data_bits: i32,
    pub map: BTreeMap<i32, i32>,
    address_nodes: usize,
    data_nodes: usize,
    internal_nodes: usize,
    address: i32,
}

impl SRAMElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = SRAMElm {
            b: ElmBase::new(x, y, 0, 14),
            chip: ChipElm::new(),
            address_bits: 4,
            data_bits: 4,
            map: BTreeMap::new(),
            address_nodes: 2,
            data_nodes: 2,
            internal_nodes: 2,
            address: 0,
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(2);
        e
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let mut e = SRAMElm {
            // Java: ChipElm ctor runs setupPins with addressBits/dataBits 0
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            chip: ChipElm::new(),
            address_bits: 0,
            data_bits: 0,
            map: BTreeMap::new(),
            address_nodes: 2,
            data_nodes: 2,
            internal_nodes: 2,
            address: 0,
        };
        e.b.no_diagonal = true;
        e.setup_pins();
        e.chip.set_size(if f & FLAG_SMALL != 0 { 1 } else { 2 });
        e.chip.read_state_volts(&mut e.b.volts, toks);
        e.address_bits = toks.next_i32().unwrap_or(4);
        e.data_bits = toks.next_i32().unwrap_or(4);
        e.setup_pins();
        // load contents; format: addr val val... -1 addr val... -1 ... -2
        loop {
            let a = match toks.next_i32() {
                Some(a) if a >= 0 => a,
                _ => break,
            };
            let mut v = match toks.next_i32() {
                Some(v) => v,
                None => break,
            };
            let mut a = a;
            e.map.insert(a, v);
            loop {
                match toks.next_i32() {
                    Some(nv) if nv >= 0 => {
                        v = nv;
                        a += 1;
                        e.map.insert(a, v);
                    }
                    _ => break,
                }
            }
        }
        e
    }

    fn setup_pins(&mut self) {
        self.chip.size_x = 2;
        self.chip.size_y = self.address_bits.max(self.data_bits) + 1;
        let mut pins = Vec::new();
        let mut we = ChipPin::new(0, SIDE_W, "WE");
        we.line_over = true;
        let mut oe = ChipPin::new(0, SIDE_E, "OE");
        oe.line_over = true;
        pins.push(we);
        pins.push(oe);
        self.address_nodes = 2;
        self.data_nodes = 2 + self.address_bits as usize;
        self.internal_nodes = 2 + self.address_bits as usize + self.data_bits as usize;
        for i in 0..self.address_bits {
            let p = ChipPin::new(
                self.chip.size_y - self.address_bits + i,
                SIDE_W,
                &format!("A{}", self.address_bits - i - 1),
            );
            pins.push(p);
        }
        for i in 0..self.data_bits {
            let mut p = ChipPin::new(
                self.chip.size_y - self.data_bits + i,
                SIDE_E,
                &format!("D{}", self.data_bits - i - 1),
            );
            p.output = true;
            pins.push(p);
        }
        self.chip.pins = pins;
        let n = self.post_count() + self.internal_node_count();
        self.b.alloc_nodes(n);
    }
}

impl CircuitElm for SRAMElm {
    fn base(&self) -> &ElmBase {
        &self.b
    }
    fn base_mut(&mut self) -> &mut ElmBase {
        &mut self.b
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn kind(&self) -> ElmKind {
        ElmKind::Sram
    }
    fn dump_type(&self) -> u32 {
        413
    }
    fn dump_extra(&self) -> String {
        let mut s = format!("{} {}", self.address_bits, self.data_bits);
        let max_i = 1 << self.address_bits;
        let mut i = 0;
        while i < max_i {
            if let Some(&val) = self.map.get(&i) {
                s.push_str(&format!(" {} {}", i, val));
                loop {
                    i += 1;
                    match self.map.get(&i) {
                        Some(&v) => s.push_str(&format!(" {}", v)),
                        None => break,
                    }
                }
                s.push_str(" -1");
            }
            i += 1;
        }
        s.push_str(" -2");
        s
    }

    fn non_linear(&self) -> bool {
        true
    }
    fn post_count(&self) -> usize {
        2 + self.address_bits as usize + self.data_bits as usize
    }
    fn internal_node_count(&self) -> usize {
        self.data_bits as usize
    }
    fn voltage_source_count(&self) -> usize {
        self.data_bits as usize
    }
    fn set_voltage_source(&mut self, n: usize, v: usize) {
        self.chip.set_voltage_source(n, v);
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn has_ground_connection(&self, n1: usize) -> bool {
        self.chip.pins[n1].output
    }
    fn get_current_into_node(&self, n: usize) -> f64 {
        self.chip.pins[n].current
    }
    fn set_current(&mut self, vn: usize, c: f64) {
        self.chip.set_current(vn, c);
    }
    fn reset(&mut self) {
        self.chip.reset(&mut self.b.volts);
    }

    fn stamp(&mut self, cx: &mut Cx) {
        for i in 0..self.data_bits as usize {
            let vs = self.chip.pins[i + self.data_nodes].volt_source;
            let ni = self.b.nodes[self.internal_nodes + i];
            cx.stamp_voltage_source_var(0, ni, vs);
            cx.stamp_non_linear(ni);
            cx.stamp_non_linear(self.b.nodes[self.data_nodes + i]);
        }
    }

    fn do_step(&mut self, cx: &mut Cx) {
        let write_enabled = self.b.volts[0] < 2.5;
        let output_enabled = self.b.volts[1] < 2.5 && !write_enabled;
        let mut address = 0i32;
        for i in 0..self.address_bits {
            if self.b.volts[self.address_nodes + i as usize] > 2.5 {
                address |= 1 << (self.address_bits - 1 - i);
            }
        }
        self.address = address;
        let data = *self.map.get(&address).unwrap_or(&0);
        for i in 0..self.data_bits as usize {
            let p = &self.chip.pins[i + self.data_nodes];
            let ni = self.b.nodes[self.internal_nodes + i];
            let nd = self.b.nodes[self.data_nodes + i];
            let v = if data & (1 << (self.data_bits - 1 - i as i32)) == 0 {
                0.0
            } else {
                5.0
            };
            cx.update_voltage_source(0, ni, p.volt_source, v);
            // small resistor if output enabled, large otherwise
            cx.stamp_resistor(ni, nd, if output_enabled { 1.0 } else { 1e8 });
        }
    }

    fn step_finished(&mut self, _cx: &mut Cx) {
        if self.b.volts[0] >= 2.5 {
            return;
        }
        let mut data = 0i32;
        for i in 0..self.data_bits {
            if self.b.volts[self.data_nodes + i as usize] > 2.5 {
                data |= 1 << (self.data_bits - 1 - i);
            }
        }
        self.map.insert(self.address, data);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        self.chip.set_points(&mut self.b);
    }
    fn get_post(&self, n: usize) -> Pt {
        self.chip.get_post(n)
    }
    fn drag(&mut self, xx: i32, yy: i32, grid: &Grid) {
        chip_drag(&mut self.b, xx, yy, grid);
        self.set_points();
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let volts = self.b.volts.clone();
        let hl = self.needs_highlight();
        self.chip.draw_chip(g, &volts, hl);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        self.chip.get_info("Static RAM", &self.b.volts, arr);
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 2 {
            Some(EditInfo::value(
                "# of Address Bits",
                self.address_bits as f64,
            ))
        } else if n == 3 {
            Some(EditInfo::value("# of Data Bits", self.data_bits as f64))
        } else if n == 4 {
            let mut s = String::new();
            let max_i = 1 << self.address_bits;
            let mut i = 0;
            while i < max_i {
                if let Some(&val) = self.map.get(&i) {
                    s.push_str(&format!("{}: {}", i, val));
                    let mut ct = 1;
                    loop {
                        i += 1;
                        match self.map.get(&i) {
                            Some(&v) => {
                                s.push(' ');
                                s.push_str(&format!("{}", v));
                                ct += 1;
                                if ct == 8 {
                                    break;
                                }
                            }
                            None => break,
                        }
                    }
                    s.push('\n');
                }
                i += 1;
            }
            Some(EditInfo::text("Contents", s))
        } else {
            flip_edit_info(n, self.b.flags)
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n < 2 {
            if apply_flip(&mut self.b.flags, n, v) {
                self.set_points();
            }
        } else if n == 2 {
            if let EditValue::Num(x) = v {
                if *x >= 2.0 && *x <= 16.0 {
                    self.address_bits = *x as i32;
                    self.setup_pins();
                    self.set_points();
                }
            }
        } else if n == 3 {
            if let EditValue::Num(x) = v {
                if *x >= 2.0 && *x <= 16.0 {
                    self.data_bits = *x as i32;
                    self.setup_pins();
                    self.set_points();
                }
            }
        } else if n == 4 {
            // Java: lenient per-line parse "addr: v v v..."
            if let EditValue::Text(s) = v {
                self.map.clear();
                for line in s.split('\n') {
                    let mut parts = line.splitn(2, ':');
                    let addr_s = parts.next().unwrap_or("").trim();
                    let vals_s = match parts.next() {
                        Some(vs) => vs,
                        None => continue,
                    };
                    let mut addr = match addr_s.parse::<i32>() {
                        Ok(a) => a,
                        Err(_) => continue,
                    };
                    for tok in vals_s.split(' ').filter(|t| !t.trim().is_empty()) {
                        match tok.trim().parse::<i32>() {
                            Ok(val) => {
                                self.map.insert(addr, val);
                                addr += 1;
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        }
        false
    }
}
