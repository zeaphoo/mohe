//! TextElm, port of TextElm.java (extends GraphicElm).

use super::{EditInfo, EditValue, ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::draw::DrawCtx;
use crate::geom::Grid;

pub const FLAG_CENTER: u32 = 1;
pub const FLAG_BAR: u32 = 2;
pub const FLAG_ESCAPE: u32 = 4;

pub struct TextElm {
    pub b: ElmBase,
    pub text: String,
    pub lines: Vec<String>,
    pub size: i32,
}

impl TextElm {
    pub fn new(x: i32, y: i32) -> Self {
        TextElm {
            b: ElmBase::new(x, y, 0, 0),
            text: "hello".to_string(),
            lines: vec!["hello".to_string()],
            size: 24,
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
        let size = toks.next_i32().unwrap_or(24);
        let mut text = toks.next_str().unwrap_or("hello").to_string();
        if f & FLAG_ESCAPE == 0 {
            // old-style dump before escape/unescape: rest of line is the text
            while toks.has_more() {
                if let Some(t) = toks.next_str() {
                    text.push(' ');
                    text.push_str(t);
                }
            }
            text = text.replace("%2b", "+").replace("%2B", "+");
        } else {
            text = crate::dump::unescape(&text);
        }
        let mut e = TextElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 0),
            text,
            lines: Vec::new(),
            size,
        };
        e.split();
        e
    }

    // Java split(): literal "\n" (backslash-n) sequences break lines; other
    // backslashes are removed.
    fn split(&mut self) {
        let mut lines: Vec<String> = Vec::new();
        let mut sb: Vec<char> = self.text.chars().collect();
        let mut i = 0usize;
        while i < sb.len() {
            if sb[i] == '\\' {
                sb.remove(i);
                if i < sb.len() {
                    if sb[i] == 'n' {
                        lines.push(sb[..i].iter().collect());
                        sb.drain(..=i);
                        i = 0;
                        continue;
                    }
                }
            }
            i += 1;
        }
        lines.push(sb.iter().collect());
        self.lines = lines;
    }
}

impl CircuitElm for TextElm {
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
        ElmKind::Text
    }
    fn dump_type(&self) -> u32 {
        b'x' as u32
    }
    fn dump_flags(&self) -> u32 {
        // Java dump() does flags |= FLAG_ESCAPE before dumping
        self.b.flags | FLAG_ESCAPE
    }
    fn dump_extra(&self) -> String {
        format!("{} {}", self.size, crate::dump::escape(&self.text))
    }

    fn post_count(&self) -> usize {
        0 // GraphicElm
    }
    fn is_graphic(&self) -> bool {
        true
    }

    // Java drag: no grid snapping, element just follows the mouse
    fn drag(&mut self, xx: i32, yy: i32, _grid: &Grid) {
        self.b.x = xx;
        self.b.y = yy;
        self.b.x2 = xx + 16;
        self.b.y2 = yy;
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.light_gray_color()
        });
        let sz = self.size as f64;
        let mut cury = self.b.y;
        let (x0, y0) = (self.b.x, self.b.y);
        self.b.set_bbox(x0, y0, x0, y0);
        for s in self.lines.clone() {
            let sw = g.g.text_width(&s, sz) as i32;
            let tx = self.b.x;
            // Java FLAG_CENTER centers on canvas width; DrawBackend exposes no
            // canvas size, so centering is approximated by keeping x (see note).
            g.g.text(&s, tx as f64, cury as f64, sz);
            if self.b.flags & FLAG_BAR != 0 {
                let by = cury - sz as i32;
                g.g.line(tx, by, tx + sw - 1, by);
            }
            self.b.adjust_bbox(tx, cury - sz as i32, tx + sw, cury + 3);
            cury += sz as i32 + 3;
        }
        self.b.x2 = self.b.bounding_box.x + self.b.bounding_box.w;
        self.b.y2 = self.b.bounding_box.y + self.b.bounding_box.h;
    }

    fn get_info(&self, arr: &mut Vec<String>) {
        arr.push(self.text.clone());
    }

    fn get_edit_info(&self, n: usize) -> Option<EditInfo> {
        match n {
            0 => Some(EditInfo::text("Text", self.text.clone())),
            1 => Some(EditInfo::value("Size", self.size as f64)),
            2 => Some(EditInfo::checkbox("Center", self.b.flags & FLAG_CENTER != 0)),
            3 => Some(EditInfo::checkbox("Draw Bar On Top", self.b.flags & FLAG_BAR != 0)),
            _ => None,
        }
    }
    fn set_edit_value(&mut self, n: usize, v: &EditValue) -> bool {
        match n {
            0 => {
                if let EditValue::Text(t) = v {
                    self.text = t.clone();
                    self.split();
                }
            }
            1 => {
                if let EditValue::Num(x) = v {
                    self.size = *x as i32;
                }
            }
            2 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.b.flags |= FLAG_CENTER;
                    } else {
                        self.b.flags &= !FLAG_CENTER;
                    }
                }
            }
            3 => {
                if let EditValue::Bool(b) = v {
                    if *b {
                        self.b.flags |= FLAG_BAR;
                    } else {
                        self.b.flags &= !FLAG_BAR;
                    }
                }
            }
            _ => {}
        }
        false
    }
}
