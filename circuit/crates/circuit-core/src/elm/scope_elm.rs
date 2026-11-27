//! ScopeElmElm, port of ScopeElm.java (dump type 403).
//!
//! Java embeds a full Scope object (UI); the scope UI lives in the app crate
//! here, so this element only stores the scope settings string verbatim
//! (Java: scope dump with spaces replaced by '_') and draws a labeled box.
//! No posts, no electrical behavior.

use super::{ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::draw::DrawCtx;

pub struct ScopeElmElm {
    pub b: ElmBase,
    // scope settings string exactly as it appears in the dump line
    scope_str: String,
    label: String,
}

impl ScopeElmElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = ScopeElmElm {
            b: ElmBase::new(x, y, 0, 0),
            scope_str: String::new(),
            label: "scope".to_string(),
        };
        // Java ctor: x2 = x+128, y2 = y+64
        e.b.x2 = x + 128;
        e.b.y2 = y + 64;
        e.b.set_points_inner();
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
        let scope_str = toks.next_str().unwrap_or("").to_string();
        ScopeElmElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 0),
            scope_str,
            label: "scope".to_string(),
        }
    }

    pub fn scope_str(&self) -> &str {
        &self.scope_str
    }
    pub fn set_scope_str(&mut self, s: String) {
        self.scope_str = s;
    }
    pub fn scope_label(&self) -> &str {
        &self.label
    }
    pub fn set_scope_label(&mut self, s: impl Into<String>) {
        self.label = s.into();
    }
}

impl CircuitElm for ScopeElmElm {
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
        ElmKind::Scope
    }
    fn dump_type(&self) -> u32 {
        403
    }
    fn dump_extra(&self) -> String {
        self.scope_str.clone()
    }

    fn post_count(&self) -> usize {
        0 // Java ScopeElm.getPostCount
    }
    fn can_view_in_scope(&self) -> bool {
        false
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        let (x, y, x2, y2) = (self.b.x, self.b.y, self.b.x2, self.b.y2);
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            g.white_color()
        });
        // approximation of Java elmScope.draw: labeled box where the scope renders
        let (rx, ry) = (x.min(x2), y.min(y2));
        let (rw, rh) = ((x2 - x).abs(), (y2 - y).abs());
        g.g.draw_rect(rx, ry, rw, rh);
        let s = if self.label.is_empty() { "scope" } else { &self.label };
        let sz = g.font_size;
        g.g.text(s, rx as f64 + 4.0, ry as f64 + sz + 2.0, sz);
        let (p1, p2) = (self.b.point1, self.b.point2);
        self.b.set_bbox_w(p1, p2, 0.0);
        self.draw_posts(g);
    }
}
