//! Colors, port of CircuitJS1 Color.java.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[allow(non_upper_case_globals)]
impl Color {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b }
    }
    pub const WHITE: Color = Color::new(255, 255, 255);
    pub const LIGHT_GRAY: Color = Color::new(192, 192, 192);
    pub const GRAY: Color = Color::new(128, 128, 128);
    pub const DARK_GRAY: Color = Color::new(64, 64, 64);
    pub const BLACK: Color = Color::new(0, 0, 0);
    pub const RED: Color = Color::new(255, 0, 0);
    pub const PINK: Color = Color::new(255, 175, 175);
    pub const ORANGE: Color = Color::new(255, 200, 0);
    pub const YELLOW: Color = Color::new(255, 255, 0);
    pub const GREEN: Color = Color::new(0, 255, 0);
    pub const MAGENTA: Color = Color::new(255, 0, 255);
    pub const CYAN: Color = Color::new(0, 255, 255);
    pub const BLUE: Color = Color::new(0, 0, 255);

    // mixture of c1 and c2, like Java Color(c1, c2, mix)
    pub fn mix(c1: Color, c2: Color, mix: f64) -> Color {
        let m0 = 1.0 - mix;
        Color {
            r: (c1.r as f64 * m0 + c2.r as f64 * mix) as u8,
            g: (c1.g as f64 * m0 + c2.g as f64 * mix) as u8,
            b: (c1.b as f64 * m0 + c2.b as f64 * mix) as u8,
        }
    }

    pub fn from_hex(s: &str) -> Color {
        if s.starts_with('#') && s.len() == 7 {
            let r = u8::from_str_radix(&s[1..3], 16).unwrap_or(0);
            let g = u8::from_str_radix(&s[3..5], 16).unwrap_or(0);
            let b = u8::from_str_radix(&s[5..7], 16).unwrap_or(0);
            return Color { r, g, b };
        }
        Color::BLACK
    }
}
