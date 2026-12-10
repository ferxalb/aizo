//! Core 2D geometry primitives: `Point`, `Size`, `Insets`, and half-open `Rect` `[x0, x1) x [y0, y1)`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

impl Size {
    pub const fn new(w: i32, h: i32) -> Self {
        Self { w, h }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Insets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Insets {
    pub const fn all(v: i32) -> Self {
        Self {
            left: v,
            top: v,
            right: v,
            bottom: v,
        }
    }

    pub const fn xy(x: i32, y: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x,
            bottom: y,
        }
    }
}

/// Axis-aligned integer rectangle, half-open `[x0, x1) x [y0, y1)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        }
    }

    pub const fn from_edges(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub const fn width(&self) -> i32 {
        if self.x1 > self.x0 {
            self.x1 - self.x0
        } else {
            0
        }
    }

    pub const fn height(&self) -> i32 {
        if self.y1 > self.y0 {
            self.y1 - self.y0
        } else {
            0
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub const fn area(&self) -> u64 {
        if self.is_empty() {
            0
        } else {
            (self.x1 - self.x0) as u64 * (self.y1 - self.y0) as u64
        }
    }

    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    pub const fn overlaps(&self, other: Rect) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.x0 < other.x1
            && other.x0 < self.x1
            && self.y0 < other.y1
            && other.y0 < self.y1
    }

    pub fn union(self, other: Rect) -> Rect {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Rect {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    pub fn intersect(self, other: Rect) -> Rect {
        Rect {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    pub fn clip(self, w: i32, h: i32) -> Rect {
        Rect {
            x0: self.x0.max(0),
            y0: self.y0.max(0),
            x1: self.x1.min(w),
            y1: self.y1.min(h),
        }
    }

    pub fn inset(self, ins: Insets) -> Rect {
        Rect {
            x0: self.x0 + ins.left,
            y0: self.y0 + ins.top,
            x1: self.x1 - ins.right,
            y1: self.y1 - ins.bottom,
        }
    }

    pub fn expand(self, pad: i32) -> Rect {
        Rect {
            x0: self.x0 - pad,
            y0: self.y0 - pad,
            x1: self.x1 + pad,
            y1: self.y1 + pad,
        }
    }

    /// The parts of `self` outside `cut`: full-width bands above and below,
    /// then the left and right pieces of the middle rows. Pieces may be empty.
    pub fn subtract(self, cut: Rect) -> [Rect; 4] {
        let c = self.intersect(cut);
        if c.is_empty() {
            return [self, Rect::default(), Rect::default(), Rect::default()];
        }
        [
            Rect::from_edges(self.x0, self.y0, self.x1, c.y0),
            Rect::from_edges(self.x0, c.y1, self.x1, self.y1),
            Rect::from_edges(self.x0, c.y0, c.x0, c.y1),
            Rect::from_edges(c.x1, c.y0, self.x1, c.y1),
        ]
    }

    pub const fn translate(self, dx: i32, dy: i32) -> Rect {
        Rect {
            x0: self.x0 + dx,
            y0: self.y0 + dy,
            x1: self.x1 + dx,
            y1: self.y1 + dy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_operations() {
        let a = Rect::new(10, 10, 20, 20);
        let b = Rect::new(20, 15, 20, 20);
        assert!(a.overlaps(b));
        assert_eq!(a.intersect(b), Rect::from_edges(20, 15, 30, 30));
        assert_eq!(a.union(b), Rect::from_edges(10, 10, 40, 35));
        assert_eq!(a.inset(Insets::all(4)), Rect::new(14, 14, 12, 12));
        assert_eq!(a.expand(2), Rect::new(8, 8, 24, 24));
        let parts = a.subtract(b);
        assert_eq!(
            parts.iter().map(|p| p.area()).sum::<u64>(),
            a.area() - a.intersect(b).area()
        );
        assert!(parts.iter().all(|p| p.is_empty() || !p.overlaps(b)));
        assert_eq!(a.subtract(Rect::new(50, 50, 2, 2))[0], a);
    }
}
