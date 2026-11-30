//! The mouse's cursor, drawn over the frame from a saved patch: moving it
//! puts back what was under it and redraws nothing else, so only the rows
//! it leaves and reaches are sent to the panel.

use gh0st_ui::widgets;
use gh0st_ui::{Canvas, Color, Rect};

pub(crate) struct Cursor {
    /// Where its tip is wanted, on the canvas.
    at: (i32, i32),
    /// It shows: a pointer moved since the last key.
    pub shown: bool,
    /// Where it is on the canvas now, and the pixels it covers there,
    /// row by row. The patch's storage is kept, so a move allocates
    /// nothing.
    drawn: Option<Rect>,
    under: Vec<Color>,
    /// When it last moved on screen, for pacing.
    pub moved_at: u64,
}

impl Cursor {
    pub fn new() -> Cursor {
        let r = widgets::cursor_rect(0, 0);
        Cursor {
            at: (0, 0),
            shown: false,
            drawn: None,
            under: Vec::with_capacity((r.w * r.h) as usize),
            moved_at: 0,
        }
    }

    /// Shows it with its tip at `(x, y)`, kept inside `bounds`.
    pub fn to(&mut self, x: i32, y: i32, bounds: Rect) {
        let x = x.clamp(bounds.x, (bounds.right() - 1).max(bounds.x));
        let y = y.clamp(bounds.y, (bounds.bottom() - 1).max(bounds.y));
        self.at = (x, y);
        self.shown = true;
    }

    /// The canvas lags what is wanted.
    pub fn pending(&self) -> bool {
        match self.drawn {
            Some(r) => !self.shown || (r.x, r.y) != self.at,
            None => self.shown,
        }
    }

    /// Puts back what was under it. The rect it left, if it was drawn.
    pub fn erase(&mut self, c: &mut Canvas) -> Option<Rect> {
        let r = self.drawn.take()?;
        let w = r.w as usize;
        for (i, y) in (r.y..r.bottom()).enumerate() {
            let row = &mut c.row_mut(y)[r.x as usize..r.x as usize + w];
            row.copy_from_slice(&self.under[i * w..(i + 1) * w]);
        }
        Some(r)
    }

    /// Saves what is under it and draws it, if it shows. The rect it
    /// covers, clipped to the canvas.
    pub fn draw(&mut self, c: &mut Canvas) -> Option<Rect> {
        if !self.shown {
            return None;
        }
        let (x, y) = self.at;
        let r = widgets::cursor_rect(x, y).intersect(&c.bounds());
        if r.w <= 0 || r.h <= 0 {
            return None;
        }
        self.under.clear();
        for y in r.y..r.bottom() {
            self.under
                .extend_from_slice(&c.row(y)[r.x as usize..(r.x + r.w) as usize]);
        }
        widgets::cursor(c, x, y);
        self.drawn = Some(r);
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_it_puts_back_what_was_under_it() {
        let mut c = Canvas::new(40, 30);
        for y in 0..30 {
            for x in 0..40 {
                c.set(x, y, (x * 31 + y) as Color);
            }
        }
        let before = c.clone();
        let mut k = Cursor::new();
        assert!(!k.pending(), "hidden until a pointer moves");
        k.to(5, 5, c.bounds());
        assert!(k.pending());
        assert!(k.draw(&mut c).is_some());
        assert!(!k.pending());
        assert_ne!(c.pixels(), before.pixels());
        // Near the corner it is clipped, and the tip stays on the canvas.
        k.erase(&mut c);
        k.to(99, 99, c.bounds());
        let r = k.draw(&mut c).unwrap();
        assert_eq!((r.x, r.y, r.right(), r.bottom()), (39, 29, 40, 30));
        k.erase(&mut c);
        assert_eq!(c.pixels(), before.pixels());
        k.shown = false;
        assert!(k.draw(&mut c).is_none());
    }
}
