//! Geometry helpers, ported from CircuitJS1's Point usage in CircuitElm.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Pt {
    pub x: i32,
    pub y: i32,
}

impl Pt {
    pub fn new(x: i32, y: i32) -> Self {
        Pt { x, y }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
    pub fn translate(&mut self, dx: i32, dy: i32) {
        self.x += dx;
        self.y += dy;
    }
}

pub fn sign(x: i32) -> i32 {
    if x < 0 {
        -1
    } else if x == 0 {
        0
    } else {
        1
    }
}

pub fn distance(a: Pt, b: Pt) -> f64 {
    let x = (a.x - b.x) as f64;
    let y = (a.y - b.y) as f64;
    (x * x + y * y).sqrt()
}

pub fn distance_sq(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    dx * dx + dy * dy
}

// calculate point fraction f between a and b, linearly interpolated (Java interpPoint)
pub fn interp_point(a: Pt, b: Pt, f: f64) -> Pt {
    Pt {
        x: (a.x as f64 * (1.0 - f) + b.x as f64 * f + 0.48).floor() as i32,
        y: (a.y as f64 * (1.0 - f) + b.y as f64 * f + 0.48).floor() as i32,
    }
}

// point fraction f along a-b, offset perpendicular by g (Java interpPoint(a,b,c,f,g))
pub fn interp_point_off(a: Pt, b: Pt, f: f64, g: f64) -> Pt {
    let gx = (b.y - a.y) as f64;
    let gy = (a.x - b.x) as f64;
    let g = g / (gx * gx + gy * gy).sqrt();
    Pt {
        x: (a.x as f64 * (1.0 - f) + b.x as f64 * f + g * gx + 0.48).floor() as i32,
        y: (a.y as f64 * (1.0 - f) + b.y as f64 * f + g * gy + 0.48).floor() as i32,
    }
}

// two points fraction f along a-b, offset perpendicular by +/-g (Java interpPoint2)
pub fn interp_point2(a: Pt, b: Pt, f: f64, g: f64) -> (Pt, Pt) {
    let gx = (b.y - a.y) as f64;
    let gy = (a.x - b.x) as f64;
    let g = g / (gx * gx + gy * gy).sqrt();
    let bx = a.x as f64 * (1.0 - f) + b.x as f64 * f;
    let by = a.y as f64 * (1.0 - f) + b.y as f64 * f;
    (
        Pt {
            x: (bx + g * gx + 0.48).floor() as i32,
            y: (by + g * gy + 0.48).floor() as i32,
        },
        Pt {
            x: (bx - g * gx + 0.48).floor() as i32,
            y: (by - g * gy + 0.48).floor() as i32,
        },
    )
}

// grid snapping, as in CirSim.snapGrid
pub struct Grid {
    pub size: i32, // 16 normally, 8 if small grid
}

impl Grid {
    pub fn new(size: i32) -> Self {
        Grid { size }
    }
    pub fn snap(&self, v: i32) -> i32 {
        let mask = !(self.size - 1);
        let round = self.size / 2 - 1;
        (v + round) & mask
    }
}
