//! RawElm: passthrough for dump types not yet implemented, so files
//! round-trip completely. Does not simulate.

use super::{ElmBase, ElmKind, CircuitElm};
use crate::draw::DrawCtx;

pub struct RawElm {
    pub b: ElmBase,
    pub type_code: u32,
    pub extra: String, // remaining tokens verbatim
}

impl RawElm {
    pub fn from_dump(
        type_code: u32,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        f: u32,
        extra: String,
    ) -> Self {
        RawElm {
            b: ElmBase::from_dump(x, y, x2, y2, f, 2),
            type_code,
            extra,
        }
    }
}

impl CircuitElm for RawElm {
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
        ElmKind::Raw
    }
    // electrically inert: unknown types are skipped in Java, so their posts
    // must not participate in connectivity (default get_connection=true
    // would falsely short nodes together)
    fn connection_node_count(&self) -> usize {
        0
    }
    fn get_connection(&self, _n1: usize, _n2: usize) -> bool {
        false
    }
    fn dump_type(&self) -> u32 {
        self.type_code
    }
    fn dump_extra(&self) -> String {
        self.extra.clone()
    }
    fn draw(&mut self, g: &mut DrawCtx) {
        // draw a faint line so unsupported parts are at least visible
        let (p1, p2) = (self.b.point1, self.b.point2);
        g.g.set_color(crate::color::Color::DARK_GRAY);
        g.g.line(p1.x, p1.y, p2.x, p2.y);
        self.b.set_bbox_w(p1, p2, 3.0);
    }
}
