//! DrawBackend implementation over egui's Painter (glow/WebGL).

use circuit_core::color::Color;
use circuit_core::draw::DrawBackend;
use circuit_core::geom::Pt;
use egui::{Color32, FontId, Pos2, Stroke, Painter};

pub struct EguiBackend<'a> {
    pub painter: &'a Painter,
    pub zoom: f64,
    pub pan_x: f64,
    pub pan_y: f64,
    color: Color32,
    line_width: f64,
}

impl<'a> EguiBackend<'a> {
    pub fn new(painter: &'a Painter, zoom: f64, pan_x: f64, pan_y: f64) -> Self {
        EguiBackend {
            painter,
            zoom,
            pan_x,
            pan_y,
            color: Color32::WHITE,
            line_width: 1.0,
        }
    }

    fn sp(&self, x: f64, y: f64) -> Pos2 {
        Pos2::new(
            (x * self.zoom + self.pan_x) as f32,
            (y * self.zoom + self.pan_y) as f32,
        )
    }

    fn stroke(&self) -> Stroke {
        Stroke::new((self.line_width * self.zoom.max(0.3)) as f32, self.color)
    }
}

impl DrawBackend for EguiBackend<'_> {
    fn set_color(&mut self, c: Color) {
        self.color = Color32::from_rgb(c.r, c.g, c.b);
    }
    fn set_line_width(&mut self, w: f64) {
        self.line_width = w;
    }
    fn set_dash(&mut self, _on: u32, _off: u32) {
        // egui strokes have no dash support; ignored
    }
    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        self.painter.line_segment(
            [self.sp(x1 as f64, y1 as f64), self.sp(x2 as f64, y2 as f64)],
            self.stroke(),
        );
    }
    fn polyline(&mut self, pts: &[Pt]) {
        if pts.len() < 2 {
            return;
        }
        let stroke = self.stroke();
        for i in 0..pts.len() {
            let a = &pts[i];
            let b = &pts[(i + 1) % pts.len()];
            self.painter
                .line_segment([self.sp(a.x as f64, a.y as f64), self.sp(b.x as f64, b.y as f64)], stroke);
        }
    }
    fn fill_polygon(&mut self, pts: &[Pt]) {
        let points: Vec<Pos2> = pts
            .iter()
            .map(|p| self.sp(p.x as f64, p.y as f64))
            .collect();
        self.painter.add(egui::Shape::convex_polygon(
            points,
            self.color,
            Stroke::NONE,
        ));
    }
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let p0 = self.sp(x as f64, y as f64);
        let p1 = self.sp((x + w) as f64, (y + h) as f64);
        self.painter
            .rect_filled(egui::Rect::from_min_max(p0, p1), 0.0, self.color);
    }
    fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let p0 = self.sp(x as f64, y as f64);
        let p1 = self.sp((x + w) as f64, (y + h) as f64);
        self.painter.rect_stroke(
            egui::Rect::from_min_max(p0, p1),
            0.0,
            self.stroke(),
            egui::StrokeKind::Middle,
        );
    }
    fn fill_oval(&mut self, x: i32, y: i32, w: i32, _h: i32) {
        let c = self.sp(x as f64 + w as f64 / 2.0, y as f64 + w as f64 / 2.0);
        self.painter
            .circle_filled(c, (w as f64 / 2.0 * self.zoom) as f32, self.color);
    }
    fn stroke_circle(&mut self, cx: i32, cy: i32, r: f64) {
        self.painter.circle_stroke(
            self.sp(cx as f64, cy as f64),
            (r * self.zoom) as f32,
            self.stroke(),
        );
    }
    fn fill_circle(&mut self, cx: i32, cy: i32, r: f64) {
        self.painter.circle_filled(
            self.sp(cx as f64, cy as f64),
            (r * self.zoom) as f32,
            self.color,
        );
    }
    fn arc(&mut self, cx: f64, cy: f64, r: f64, a0: f64, a1: f64) {
        let n = (((a1 - a0).abs() / 0.2).ceil() as usize).max(2);
        let stroke = self.stroke();
        let mut prev = self.sp(cx + r * a0.cos(), cy + r * a0.sin());
        for i in 1..=n {
            let a = a0 + (a1 - a0) * i as f64 / n as f64;
            let p = self.sp(cx + r * a.cos(), cy + r * a.sin());
            self.painter.line_segment([prev, p], stroke);
            prev = p;
        }
    }
    // text with left edge at x, baseline at y (approx: bottom-aligned)
    fn text(&mut self, s: &str, x: f64, y: f64, sz: f64) {
        let sz = (sz * self.zoom) as f32;
        if sz < 2.0 {
            return;
        }
        self.painter.text(
            self.sp(x, y),
            egui::Align2::LEFT_BOTTOM,
            s,
            FontId::proportional(sz),
            self.color,
        );
    }
    fn text_width(&mut self, s: &str, sz: f64) -> f64 {
        self.painter.fonts(|f| {
            f.layout_no_wrap(s.to_string(), FontId::proportional(sz as f32), Color32::WHITE)
                .size()
                .x as f64
        })
    }
}
