//! Drawing abstractions. Elements draw in circuit coordinates through a
//! `DrawBackend` implemented by the UI (egui). `DrawCtx` carries the view
//! options and voltage color scale (Java: CircuitElm statics + Graphics).

use crate::color::Color;
use crate::geom::Pt;

pub trait DrawBackend {
    fn set_color(&mut self, c: Color);
    fn set_line_width(&mut self, w: f64);
    fn set_dash(&mut self, on: u32, off: u32);
    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32);
    // closed polyline stroke (Java drawPolyline does closePath)
    fn polyline(&mut self, pts: &[Pt]);
    fn fill_polygon(&mut self, pts: &[Pt]);
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32);
    fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32);
    // Java fillOval(x,y,w,h) uses width for both axes
    fn fill_oval(&mut self, x: i32, y: i32, w: i32, h: i32);
    fn stroke_circle(&mut self, cx: i32, cy: i32, r: f64);
    fn fill_circle(&mut self, cx: i32, cy: i32, r: f64);
    // arc stroke, angles in radians
    fn arc(&mut self, cx: f64, cy: f64, r: f64, a0: f64, a1: f64);
    // text drawn with alphabetic baseline at (x, y), font size sz
    fn text(&mut self, s: &str, x: f64, y: f64, sz: f64);
    fn text_width(&mut self, s: &str, sz: f64) -> f64;
}

pub struct DrawCtx<'a> {
    pub g: &'a mut dyn DrawBackend,
    // view options (Java: checkboxes in CirSim)
    pub sim_running: bool,
    pub show_volts: bool,
    pub show_power: bool,
    pub show_dots: bool,
    pub show_values: bool,
    pub conductance: bool,
    pub convention: bool, // conventional current direction for dots
    pub euro_resistor: bool,
    pub euro_gate: bool,
    pub printable: bool,
    pub drag_elm_active: bool, // sim.dragElm != null
    pub drag_row_col: bool,    // mouse mode is drag row/column (suppress posts)
    // electrical display state
    pub voltage_range: f64,
    pub current_mult: f64,
    pub power_mult: f64,
    pub color_scale: [Color; 32],
    pub font_size: f64,
}

impl<'a> DrawCtx<'a> {
    pub fn new(g: &'a mut dyn DrawBackend) -> Self {
        DrawCtx {
            g,
            sim_running: true,
            show_volts: true,
            show_power: false,
            show_dots: true,
            show_values: true,
            conductance: false,
            convention: false,
            euro_resistor: false,
            euro_gate: false,
            printable: false,
            drag_elm_active: false,
            drag_row_col: false,
            voltage_range: 5.0,
            current_mult: 0.0,
            power_mult: 0.0,
            color_scale: [Color::GRAY; 32],
            font_size: 12.0,
        }
    }

    // Java CircuitElm.setColorScale
    pub fn build_color_scale(&mut self, pos: Color, neg: Color, neutral: Color) {
        for i in 0..32 {
            let v = i as f64 * 2.0 / 32.0 - 1.0;
            self.color_scale[i] = if v < 0.0 {
                Color::mix(neutral, neg, -v)
            } else {
                Color::mix(neutral, pos, v)
            };
        }
    }

    pub fn white_color(&self) -> Color {
        if self.printable {
            Color::BLACK
        } else {
            Color::WHITE
        }
    }

    pub fn light_gray_color(&self) -> Color {
        if self.printable {
            Color::BLACK
        } else {
            Color::LIGHT_GRAY
        }
    }
}
