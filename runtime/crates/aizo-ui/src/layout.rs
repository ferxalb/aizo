//! Lightweight, zero-allocation layout primitives: `VStack`, `HStack`, `Grid`, `SplitPane`, and `Align`.

use crate::geom::{Insets, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

/// Vertical stack cursor inside a bounding rectangle.
#[derive(Clone, Copy, Debug)]
pub struct VStack {
    bounds: Rect,
    y: i32,
    gap: i32,
}

impl VStack {
    pub fn new(bounds: Rect, gap: i32) -> Self {
        Self {
            bounds,
            y: bounds.y0,
            gap,
        }
    }

    pub fn padded(bounds: Rect, pad: Insets, gap: i32) -> Self {
        Self::new(bounds.inset(pad), gap)
    }

    pub fn take(&mut self, height: i32) -> Rect {
        let r = Rect::new(self.bounds.x0, self.y, self.bounds.width(), height);
        self.y += height + self.gap;
        r
    }

    pub fn space(&mut self, amount: i32) {
        self.y += amount;
    }

    pub fn remaining(&self) -> Rect {
        Rect::from_edges(self.bounds.x0, self.y, self.bounds.x1, self.bounds.y1)
    }

    pub fn cursor_y(&self) -> i32 {
        self.y
    }
}

/// Horizontal stack cursor inside a bounding rectangle.
#[derive(Clone, Copy, Debug)]
pub struct HStack {
    bounds: Rect,
    x: i32,
    gap: i32,
}

impl HStack {
    pub fn new(bounds: Rect, gap: i32) -> Self {
        Self {
            bounds,
            x: bounds.x0,
            gap,
        }
    }

    pub fn take(&mut self, width: i32) -> Rect {
        let r = Rect::new(self.x, self.bounds.y0, width, self.bounds.height());
        self.x += width + self.gap;
        r
    }

    pub fn take_aligned(&mut self, width: i32, height: i32, valign: Align) -> Rect {
        let y = match valign {
            Align::Start => self.bounds.y0,
            Align::Center => self.bounds.y0 + (self.bounds.height() - height) / 2,
            Align::End => self.bounds.y1 - height,
        };
        let r = Rect::new(self.x, y, width, height);
        self.x += width + self.gap;
        r
    }

    pub fn remaining(&self) -> Rect {
        Rect::from_edges(self.x, self.bounds.y0, self.bounds.x1, self.bounds.y1)
    }
}

/// Uniform-column grid layout helper.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub bounds: Rect,
    pub cols: usize,
    pub row_h: i32,
    pub gap_x: i32,
    pub gap_y: i32,
}

impl Grid {
    pub fn new(bounds: Rect, cols: usize, row_h: i32, gap_x: i32, gap_y: i32) -> Self {
        Self {
            bounds,
            cols: cols.max(1),
            row_h,
            gap_x,
            gap_y,
        }
    }

    pub fn cell(&self, index: usize) -> Rect {
        let col = (index % self.cols) as i32;
        let row = (index / self.cols) as i32;
        let total_gap = self.gap_x * (self.cols as i32 - 1);
        let cw = (self.bounds.width() - total_gap) / self.cols as i32;
        let x = self.bounds.x0 + col * (cw + self.gap_x);
        let y = self.bounds.y0 + row * (self.row_h + self.gap_y);
        Rect::new(x, y, cw, self.row_h)
    }
}

/// Horizontal split pane (sidebar + divider + main content).
#[derive(Clone, Copy, Debug)]
pub struct SplitPane {
    pub sidebar: Rect,
    pub divider: Rect,
    pub content: Rect,
}

impl SplitPane {
    pub fn horizontal(bounds: Rect, sidebar_w: i32) -> Self {
        let sw = sidebar_w.clamp(0, bounds.width().saturating_sub(1));
        Self {
            sidebar: Rect::new(bounds.x0, bounds.y0, sw, bounds.height()),
            divider: Rect::new(bounds.x0 + sw, bounds.y0, 1, bounds.height()),
            content: Rect::from_edges(bounds.x0 + sw + 1, bounds.y0, bounds.x1, bounds.y1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vstack_and_grid_compute_expected_rects() {
        let mut vs = VStack::new(Rect::new(10, 20, 200, 100), 8);
        assert_eq!(vs.take(24), Rect::new(10, 20, 200, 24));
        assert_eq!(vs.take(24), Rect::new(10, 52, 200, 24));

        let g = Grid::new(Rect::new(0, 0, 212, 100), 2, 40, 12, 8);
        assert_eq!(g.cell(0), Rect::new(0, 0, 100, 40));
        assert_eq!(g.cell(1), Rect::new(112, 0, 100, 40));
        assert_eq!(g.cell(2), Rect::new(0, 48, 100, 40));
    }
}
