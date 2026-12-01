//! Where things are on the frame on screen, so a pointer acts where it
//! lands. Each frame records what it drew: a list's rows, a grid's tiles,
//! the chips. A press on one does what its keys would, so every page built
//! from the SDK's parts takes a mouse without code of its own.

use gh0st_ui::Rect;

/// What a spot on the screen stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Target {
    /// The chip over key `n`, 4 to 8.
    Chip(u8),
    /// Row `i` of the frame's list number `list` (the first drawn is 0),
    /// whose selection was row `at`.
    Row { list: u8, i: usize, at: usize },
    /// Tile `i` of the frame's grid number `grid`, whose selection was
    /// `at`. Left and Right step a grid along its rows.
    Cell { grid: u8, i: usize, at: usize },
    /// A command: a press runs it, as its key does.
    Command(u32),
    /// A key, by input code, as a printed key pill names it: held while
    /// the button is, so a held arrow keeps moving.
    Key(u16),
    /// The page's own, from [`Ui::hit`](crate::Ui::hit): only
    /// [`Page::pointer`](crate::Page::pointer) hears it.
    Raw(u32),
}

impl Target {
    /// The same thing on screen, whatever its list's selection was then.
    pub(crate) fn same_spot(self, other: Target) -> bool {
        match (self, other) {
            (Target::Row { list, i, .. }, Target::Row { list: l, i: j, .. }) => (list, i) == (l, j),
            (Target::Cell { grid, i, .. }, Target::Cell { grid: g, i: j, .. }) => {
                (grid, i) == (g, j)
            }
            (a, b) => a == b,
        }
    }
}

/// What the pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PointerKind {
    /// A button went down.
    Press,
    /// It came up.
    Release,
    /// It moved with the button down: a drag. The target and its rect are
    /// what the press landed on, wherever the pointer is now. Bare motion
    /// moves only the cursor.
    Move,
    /// The wheel turned: positive is down, a notch a step.
    Wheel(i32),
    /// The press ended with no release: the mouse was pulled out, or the
    /// shell took it back. The target and rect are what the press landed
    /// on. Drop a drag; nothing is clicked.
    Cancel,
}

/// A pointer event, as [`Page::pointer`](crate::Page::pointer) hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Pointer {
    pub kind: PointerKind,
    /// Where, in screen pixels.
    pub x: i32,
    pub y: i32,
    /// What is there, if anything the frame recorded.
    pub target: Option<Target>,
    /// The target's rect, or empty.
    pub rect: Rect,
    /// Where the press landed, for a drag: where the pointer is otherwise.
    pub from: (i32, i32),
    /// The press came from a touchscreen, not a mouse. Text a mouse drags
    /// over is selected; text a finger drags is scrolled.
    pub touch: bool,
}

impl Pointer {
    /// How far across its target the pointer is, 0 at the left edge to 1
    /// at the right: where a slider's value goes.
    pub fn fraction(&self) -> f32 {
        if self.rect.w <= 1 {
            return 0.0;
        }
        ((self.x - self.rect.x) as f32 / (self.rect.w - 1) as f32).clamp(0.0, 1.0)
    }
}

/// A list or grid as the frame drew it, in rows: what a drag on it
/// scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scroller {
    /// A grid's tiles (`Target::Cell`), or a list's rows.
    pub grid: bool,
    pub id: u8,
    /// The first row on screen, the rows that fit and the rows in all.
    pub first: usize,
    pub rows: usize,
    pub len: usize,
    /// Tiles across a row: 1 for a list.
    pub cols: usize,
    /// From one row's top to the next.
    pub pitch: i32,
}

/// The frame's spots. Cleared at the start of every frame and refilled as
/// it draws; its storage is kept, so a frame allocates nothing.
#[derive(Default)]
pub(crate) struct HitMap {
    spots: Vec<(Rect, Target)>,
    lists: u8,
    grids: u8,
    scrollers: Vec<Scroller>,
    /// A drag scrolled list or grid `id` (`grid` says which) to start at
    /// this row: the next frame lays it out there.
    scroll_to: Option<(bool, u8, usize)>,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.spots.clear();
        self.scrollers.clear();
        self.lists = 0;
        self.grids = 0;
    }

    pub fn add_scroller(&mut self, s: Scroller) {
        self.scrollers.push(s);
    }

    /// The list or grid a row or tile target belongs to.
    pub fn scroller(&self, t: Target) -> Option<Scroller> {
        let (grid, id) = match t {
            Target::Row { list, .. } => (false, list),
            Target::Cell { grid, .. } => (true, grid),
            _ => return None,
        };
        self.scrollers
            .iter()
            .find(|s| (s.grid, s.id) == (grid, id))
            .copied()
    }

    pub fn scroll_to(&mut self, grid: bool, id: u8, first: usize) {
        self.scroll_to = Some((grid, id, first));
    }

    /// The row list or grid `id` starts at this frame, if a drag moved it.
    pub fn take_scroll(&mut self, grid: bool, id: u8) -> Option<usize> {
        match self.scroll_to {
            Some((g, i, first)) if (g, i) == (grid, id) => {
                self.scroll_to = None;
                Some(first)
            }
            _ => None,
        }
    }

    pub fn add(&mut self, r: Rect, t: Target) {
        if r.w > 0 && r.h > 0 {
            self.spots.push((r, t));
        }
    }

    /// The topmost spot under `(x, y)`: what was drawn last wins.
    pub fn at(&self, x: i32, y: i32) -> Option<(Rect, Target)> {
        self.spots
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .copied()
    }

    pub fn next_list(&mut self) -> u8 {
        self.lists = self.lists.wrapping_add(1);
        self.lists - 1
    }

    pub fn next_grid(&mut self) -> u8 {
        self.grids = self.grids.wrapping_add(1);
        self.grids - 1
    }

    pub fn spots(&self) -> &[(Rect, Target)] {
        &self.spots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_drawn_wins_and_nothing_is_nowhere() {
        let mut m = HitMap::default();
        m.add(Rect::new(0, 0, 100, 100), Target::Raw(1));
        m.add(Rect::new(10, 10, 10, 10), Target::Chip(5));
        m.add(Rect::new(50, 50, 0, 10), Target::Raw(2));
        assert_eq!(m.at(15, 15).map(|h| h.1), Some(Target::Chip(5)));
        assert_eq!(m.at(50, 50).map(|h| h.1), Some(Target::Raw(1)));
        assert_eq!(m.at(200, 5), None);
        m.clear();
        assert_eq!(m.at(15, 15), None);
        assert_eq!((m.next_list(), m.next_list()), (0, 1));
    }
}
