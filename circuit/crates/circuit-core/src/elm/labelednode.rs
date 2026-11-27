//! LabeledNodeElm, port of LabeledNodeElm.java (dump type 207).

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;

use super::{draw_thick_line, EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::cx::Cx;
use crate::draw::DrawCtx;
use crate::geom::interp_point;
use crate::unitfmt::{get_current_text, get_voltage_text};

pub const FLAG_INTERNAL: u32 = 1;
pub const FLAG_ESCAPE: u32 = 4;

const CIRCLE_SIZE: f64 = 17.0;

// Java static HashMap nodeList, reset per analyze (CirSim calls resetNodeList)
static NODE_LIST: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

// Java LabeledNodeElm.resetNodeList
pub fn reset_node_list() {
    *NODE_LIST.lock().unwrap() = Some(HashMap::new());
}

pub struct LabeledNodeElm {
    pub b: ElmBase,
    pub text: String,
    // Cell: Java assigns this inside getInternalNodeCount (a &self method)
    node_number: Cell<usize>,
}

impl LabeledNodeElm {
    pub fn new(x: i32, y: i32) -> Self {
        LabeledNodeElm {
            b: ElmBase::new(x, y, 0, 2),
            text: "label".to_string(),
            node_number: Cell::new(0),
        }
    }

    pub fn from_dump(
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        toks: &mut crate::dump::Toks,
    ) -> Self {
        let mut text = toks.next_str().unwrap_or("label").to_string();
        if f & FLAG_ESCAPE == 0 {
            // old-style dump before escape/unescape: rest of line is the text
            while toks.has_more() {
                if let Some(t) = toks.next_str() {
                    text.push(' ');
                    text.push_str(t);
                }
            }
        } else {
            text = crate::dump::unescape(&text);
        }
        LabeledNodeElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            text,
            node_number: Cell::new(0),
        }
    }

    pub fn is_internal(&self) -> bool {
        self.b.flags & FLAG_INTERNAL != 0
    }
}

impl CircuitElm for LabeledNodeElm {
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
        ElmKind::LabeledNode
    }
    fn dump_type(&self) -> u32 {
        207
    }
    fn dump_flags(&self) -> u32 {
        // Java dump() does flags |= FLAG_ESCAPE before dumping
        self.b.flags | FLAG_ESCAPE
    }
    fn dump_extra(&self) -> String {
        crate::dump::escape(&self.text)
    }

    fn post_count(&self) -> usize {
        1
    }
    fn is_wire(&self) -> bool {
        true
    }
    fn voltage_source_count(&self) -> usize {
        1
    }
    fn get_voltage_diff(&self) -> f64 {
        self.b.volts[0]
    }
    fn get_current_into_node(&self, _n: usize) -> f64 {
        -self.b.current
    }
    fn set_current(&mut self, _vn: usize, c: f64) {
        self.b.current = -c;
    }

    // node 0 is the terminal, node 1 is the internal node shared by all
    // labeled nodes with the same name
    fn connection_node_count(&self) -> usize {
        2
    }
    fn connection_node(&self, n: usize) -> usize {
        if n == 0 {
            self.b.nodes[0]
        } else {
            self.node_number.get()
        }
    }

    fn internal_node_count(&self) -> usize {
        let mut list = NODE_LIST.lock().unwrap();
        let Some(map) = list.as_mut() else {
            // nodeList == null can happen at startup (Java parity)
            return 0;
        };
        if let Some(&nn) = map.get(&self.text) {
            // node assigned already
            self.node_number.set(nn);
            return 0;
        }
        1
    }

    fn set_node(&mut self, p: usize, n: usize) {
        self.b.nodes[p] = n;
        if p == 1 {
            // assign new node (Java nodeList.put(text, n))
            if let Some(map) = NODE_LIST.lock().unwrap().as_mut() {
                map.insert(self.text.clone(), n);
            }
            self.node_number.set(n);
        }
    }

    fn stamp(&mut self, cx: &mut Cx) {
        let (nn, n0, vs) = (self.node_number.get(), self.b.nodes[0], self.b.volt_source);
        cx.stamp_voltage_source(nn, n0, vs, 0.0);
    }

    fn set_points(&mut self) {
        self.b.set_points_inner();
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.lead1 = interp_point(p1, p2, 1.0 - CIRCLE_SIZE / self.b.dn);
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        self.set_voltage_color(g, self.b.volts[0]);
        let (p1, l1) = (self.b.point1, self.b.lead1);
        draw_thick_line(g, p1, l1);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.white_color()
        });
        self.set_power_color(g);
        let mut str_ = self.text.clone();
        let mut line_over = false;
        if let Some(rest) = str_.strip_prefix('/') {
            line_over = true;
            str_ = rest.to_string();
        }
        let sz = g.font_size;
        let w = g.g.text_width(&str_, sz);
        g.g.text(&str_, self.b.x2 as f64 - w / 2.0, self.b.y2 as f64 + sz * 0.35, sz);
        if line_over {
            // Java: asc = currentFontSize, bar drawn above the text
            let ya = self.b.y2 - sz as i32;
            let hw = (w / 2.0) as i32;
            g.g.line(self.b.x2 - hw, ya, self.b.x2 + hw, ya);
        }
        self.update_dot_count(g);
        let cc = self.b.cur_count;
        self.draw_dots(g, p1, l1, cc);
        let ps2 = interp_point(p1, self.b.point2, 1.0 + 11.0 / self.b.dn);
        self.b.set_bbox_w(p1, ps2, CIRCLE_SIZE);
        self.draw_posts(g);
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(self.text.clone());
        arr.push(format!("I = {}", get_current_text(self.get_current())));
        arr.push(format!("V = {}", get_voltage_text(self.b.volts[0])));
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        if n == 0 {
            Some(EditInfo::text("Text", self.text.clone()))
        } else if n == 1 {
            Some(EditInfo::checkbox("Internal Node", self.is_internal()))
        } else {
            None
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        if n == 0 {
            if let EditValue::Text(t) = v {
                self.text = t.clone();
            }
        } else if n == 1 {
            if let EditValue::Bool(b) = v {
                if *b {
                    self.b.flags |= FLAG_INTERNAL;
                } else {
                    self.b.flags &= !FLAG_INTERNAL;
                }
            }
        }
        false
    }
}
