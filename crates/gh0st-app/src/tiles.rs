//! A grid of tiles: a gallery of pictures, a folder of images. It keeps
//! the selection and the scroll and lays the tiles out;
//! [`Ui::pictures`](crate::Ui::pictures) draws them. The arrows move it:
//! bind them with [`Commands::arrows`](crate::Commands::arrows) and call
//! [`Tiles::step`].
//!
//! ```
//! use gh0st_app::Tiles;
//! use gh0st_app::gfx::Rect;
//!
//! let mut grid = Tiles::new(5, 3);
//! grid.set_len(12);
//! grid.step(1, 1);
//! assert_eq!(grid.at(), 6);
//! let shown: Vec<usize> = grid
//!     .layout(Rect::new(0, 18, 320, 132), (53, 40), 3)
//!     .map(|(i, _)| i)
//!     .collect();
//! assert_eq!(shown, (0..12).collect::<Vec<_>>());
//! ```

use gh0st_ui::Rect;
use gh0st_ui::theme::Metrics;
use std::cell::Cell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tiles {
    len: usize,
    at: usize,
    /// The first row on screen.
    top: Cell<usize>,
    /// What fits, learned again from each frame a grid of pictures draws.
    cols: Cell<usize>,
    rows: Cell<usize>,
}

impl Tiles {
    /// A grid `cols` wide with `rows` on screen at once.
    pub fn new(cols: usize, rows: usize) -> Tiles {
        Tiles {
            len: 0,
            at: 0,
            top: Cell::new(0),
            cols: Cell::new(cols.max(1)),
            rows: Cell::new(rows.max(1)),
        }
    }

    /// A grid of pictures as [`Ui::pictures`](crate::Ui::pictures) lays
    /// it out between the top bar and the action bar of a screen with
    /// metrics `m`. A detail panel under the page leaves fewer rows, which
    /// the first frame learns.
    pub fn fitting(m: &Metrics) -> Tiles {
        let page = Rect::new(0, m.bar_h, m.width, m.height - m.bar_h - m.hint_h);
        let (cols, rows) = fit(m, inner(m, page));
        Tiles::new(cols, rows)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The selected tile.
    pub fn at(&self) -> usize {
        self.at
    }

    /// Tiles across.
    pub fn cols(&self) -> usize {
        self.cols.get()
    }

    /// How many tiles there are now: the selection stays on one that is.
    pub fn set_len(&mut self, n: usize) {
        self.len = n;
        self.select(self.at);
    }

    /// Selects tile `i`, or the last, and scrolls it into view.
    pub fn select(&mut self, i: usize) {
        self.at = i.min(self.len.saturating_sub(1));
        self.scroll();
    }

    fn scroll(&self) {
        let (row, top, rows) = (self.at / self.cols(), self.top.get(), self.rows.get());
        if row < top {
            self.top.set(row);
        } else if row >= top + rows {
            self.top.set(row + 1 - rows);
        }
    }

    /// As [`List::scroll_to`](crate::List): a drag moved the first row.
    pub(crate) fn scroll_to(&self, top: usize) {
        self.top.set(top);
    }

    /// The rows on screen, at the last frame.
    pub(crate) fn rows(&self) -> usize {
        self.rows.get()
    }

    /// What a frame found room for: the selection stays in view.
    pub(crate) fn fit(&self, cols: usize, rows: usize) {
        let first = self.top.get() * self.cols();
        self.cols.set(cols.max(1));
        self.rows.set(rows.max(1));
        // The first tile shown stays in the top row.
        self.top.set(first / self.cols());
        self.scroll();
    }

    /// Moves by `dx` tiles across and `dy` rows down. Across runs on into
    /// the next row; down stops at the last tile. True when it moved.
    pub fn step(&mut self, dx: isize, dy: isize) -> bool {
        if self.len == 0 {
            return false;
        }
        let last = self.len as isize - 1;
        let to = (self.at as isize + dx + dy * self.cols() as isize).clamp(0, last);
        let moved = to as usize != self.at;
        self.select(to as usize);
        moved
    }

    /// The first tile on screen and how many fit: for a scrollbar.
    pub fn window(&self) -> (usize, usize) {
        let cols = self.cols();
        (self.top.get() * cols, self.rows.get() * cols)
    }

    /// The tiles on screen, each with its place: `tile` sized, `gap` apart,
    /// the grid centred across `area` and starting at its top.
    pub fn layout(
        &self,
        area: Rect,
        tile: (i32, i32),
        gap: i32,
    ) -> impl Iterator<Item = (usize, Rect)> {
        let cols = self.cols();
        let w = cols as i32 * tile.0 + (cols as i32 - 1) * gap;
        let x0 = area.x + (area.w - w) / 2;
        let (first, n) = self.window();
        let end = (first + n).min(self.len);
        (first..end).map(move |i| {
            let k = i - first;
            let (col, row) = ((k % cols) as i32, (k / cols) as i32);
            let r = Rect::new(
                x0 + col * (tile.0 + gap),
                area.y + row * (tile.1 + gap),
                tile.0,
                tile.1,
            );
            (i, r)
        })
    }
}

/// Where a grid of pictures goes in a page's `area`: under a strip of
/// `grid_v`, as home's grid.
pub(crate) fn inner(m: &Metrics, area: Rect) -> Rect {
    Rect::new(area.x, area.y + m.grid_v, area.w, area.h - m.grid_v)
}

/// How many pictures fit across and down `r`, with room for a scrollbar
/// either side so the grid stays centred.
pub(crate) fn fit(m: &Metrics, r: Rect) -> (usize, usize) {
    let gap = m.tile_gap;
    let cols = (r.w - 2 * m.scrollbar_w + gap) / (m.thumb_w + gap);
    let rows = (r.h + gap) / (m.thumb_h + gap);
    (cols.max(1) as usize, rows.max(1) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_down_scrolls_and_stops_at_the_last_tile() {
        let mut g = Tiles::new(5, 3);
        g.set_len(17);
        assert!(g.step(0, 3));
        assert_eq!((g.at(), g.window()), (15, (5, 15)));
        g.step(4, 0);
        assert_eq!(g.at(), 16, "across stops at the last tile");
        assert!(!g.step(0, 1));
        g.step(0, -3);
        assert_eq!((g.at(), g.window().0), (1, 0));
    }

    #[test]
    fn a_shorter_list_keeps_the_selection_on_a_tile() {
        let mut g = Tiles::new(5, 3);
        g.set_len(9);
        g.select(8);
        g.set_len(4);
        assert_eq!(g.at(), 3);
        g.set_len(0);
        assert!(!g.step(1, 0));
    }

    #[test]
    fn tiles_sit_centred_in_rows() {
        let mut g = Tiles::new(2, 2);
        g.set_len(3);
        let r: Vec<_> = g.layout(Rect::new(0, 10, 100, 100), (40, 30), 4).collect();
        assert_eq!(r[0].1, Rect::new(8, 10, 40, 30));
        assert_eq!(r[1].1, Rect::new(52, 10, 40, 30));
        assert_eq!(r[2].1, Rect::new(8, 44, 40, 30));
    }
}
