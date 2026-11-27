//! Shared drawing helpers for two-terminal elements (zigzag, coil, box),
//! implemented with basic primitives and per-segment voltage gradient.

use crate::color::Color;
use crate::draw::DrawCtx;
use crate::geom::{distance, interp_point_off, Pt};

fn seg_color(grad: bool, c1: Color, c2: Color, f: f64) -> Color {
    if grad {
        Color::mix(c1, c2, f.clamp(0.0, 1.0))
    } else {
        c1
    }
}

// US-style zigzag resistor body (Java ResistorElm draw path)
pub fn draw_zigzag(g: &mut DrawCtx, lead1: Pt, lead2: Pt, hs: f64, grad: bool, c1: Color, c2: Color) {
    let len = distance(lead1, lead2);
    if len == 0.0 {
        return;
    }
    g.g.set_line_width(3.0);
    let mut prev = lead1;
    let mut prevf = 0.0;
    for i in 0..4 {
        let f1 = (1 + 4 * i) as f64 / 16.0;
        let p1 = interp_point_off(lead1, lead2, f1, hs);
        g.g.set_color(seg_color(grad, c1, c2, (prevf + f1) / 2.0));
        g.g.line(prev.x, prev.y, p1.x, p1.y);
        let f2 = (3 + 4 * i) as f64 / 16.0;
        let p2 = interp_point_off(lead1, lead2, f2, -hs);
        g.g.set_color(seg_color(grad, c1, c2, (f1 + f2) / 2.0));
        g.g.line(p1.x, p1.y, p2.x, p2.y);
        prev = p2;
        prevf = f2;
    }
    g.g.set_color(seg_color(grad, c1, c2, (prevf + 1.0) / 2.0));
    g.g.line(prev.x, prev.y, lead2.x, lead2.y);
    g.g.set_line_width(1.0);
}

// IEC box resistor body
pub fn draw_resistor_box(g: &mut DrawCtx, lead1: Pt, lead2: Pt, hs: f64, grad: bool, c1: Color, c2: Color) {
    g.g.set_line_width(3.0);
    let corners = [
        interp_point_off(lead1, lead2, 0.0, -hs),
        interp_point_off(lead1, lead2, 1.0, -hs),
        interp_point_off(lead1, lead2, 1.0, hs),
        interp_point_off(lead1, lead2, 0.0, hs),
    ];
    g.g.set_color(seg_color(grad, c1, c2, 0.5));
    g.g.polyline(&corners);
    g.g.set_line_width(1.0);
}

// coil (inductor) body; hs flips orientation (Java drawCoil).
// draws ceil(len/11) arcs approximated with line segments, gradient colored.
pub fn draw_coil(g: &mut DrawCtx, p1: Pt, p2: Pt, hs: i32, grad: bool, c1: Color, c2: Color) {
    let len = distance(p1, p2);
    if len == 0.0 {
        return;
    }
    let ux = (p2.x - p1.x) as f64 / len;
    let uy = (p2.y - p1.y) as f64 / len;
    // perpendicular
    let vx = -uy;
    let vy = ux;
    let flip = if hs > 0 { 1.0 } else { -1.0 };
    let loop_ct = (len / 11.0).ceil() as usize;
    let segs = 12;
    g.g.set_line_width(3.0);
    for lp in 0..loop_ct {
        let start = len * lp as f64 / loop_ct as f64;
        let mid = len * (lp as f64 + 0.5) / loop_ct as f64;
        let r = len / (2.0 * loop_ct as f64);
        let end = len * (lp as f64 + 1.0) / loop_ct as f64;
        let mut prev: Option<(f64, f64)> = None;
        for s in 0..=segs {
            let a = std::f64::consts::PI + std::f64::consts::PI * s as f64 / segs as f64;
            let t = mid + r * a.cos();
            let n = r * a.sin() * flip;
            let x = p1.x as f64 + ux * t + vx * n;
            let y = p1.y as f64 + uy * t + vy * n;
            if let Some((px, py)) = prev {
                let f = (t.clamp(start, end)) / len;
                g.g.set_color(seg_color(grad, c1, c2, f));
                g.g.line(px as i32, py as i32, x as i32, y as i32);
            }
            prev = Some((x, y));
        }
    }
    g.g.set_line_width(1.0);
}
