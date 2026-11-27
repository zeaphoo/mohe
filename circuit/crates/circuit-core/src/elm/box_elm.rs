//! BoxElm, port of BoxElm.java (extends GraphicElm).

use super::{ElmBase, ElmKind, CircuitElm};
use crate::color::Color;
use crate::draw::DrawCtx;
use crate::geom::Grid;

pub struct BoxElm {
    pub b: ElmBase,
}

impl BoxElm {
    pub fn new(x: i32, y: i32) -> Self {
        let mut e = BoxElm {
            b: ElmBase::new(x, y, 0, 0),
        };
        e.b.x2 = x;
        e.b.y2 = y;
        e.b.set_bbox(x, y, x, y);
        e
    }

    pub fn from_dump(x: i32, y: i32, x2: i32, y2: i32, f: u32, _toks: &mut crate::dump::Toks) -> Self {
        let mut e = BoxElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 0),
        };
        e.b.set_bbox(x, y, x2, y2);
        e
    }
}

impl CircuitElm for BoxElm {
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
        ElmKind::Box
    }
    fn dump_type(&self) -> u32 {
        b'b' as u32
    }

    fn post_count(&self) -> usize {
        0 // GraphicElm
    }
    fn is_graphic(&self) -> bool {
        true
    }
    fn creation_failed(&self) -> bool {
        (self.b.x2 - self.b.x).abs() < 32 || (self.b.y2 - self.b.y).abs() < 32
    }

    // Java drag: no grid snapping, corner follows the mouse
    fn drag(&mut self, xx: i32, yy: i32, _grid: &Grid) {
        self.b.x2 = xx;
        self.b.y2 = yy;
    }

    fn draw(&mut self, g: &mut DrawCtx) {
        g.g.set_color(if self.needs_highlight() {
            Color::CYAN
        } else {
            Color::GRAY
        });
        let (x, y, x2, y2) = (self.b.x, self.b.y, self.b.x2, self.b.y2);
        self.b.set_bbox(x, y, x2, y2);
        g.g.set_dash(16, 6);
        // Java draws drawRect with the corners normalized per quadrant
        let (rx, ry) = (x.min(x2), y.min(y2));
        let (rw, rh) = ((x2 - x).abs(), (y2 - y).abs());
        g.g.draw_rect(rx, ry, rw, rh);
        g.g.set_dash(0, 0);
    }
}
