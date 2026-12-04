//! A level the user sets: a track, a tick at its default, and a knob at
//! the stop it is set to. Keys step it; a pointer press puts the knob
//! where it lands. [`Ui::slider`](crate::Ui::slider) draws it.
//!
//! ```
//! use gh0st_app::Slider;
//! use gh0st_app::prelude::*;
//!
//! // Light, -2 to +2 in thirds, at 0.
//! let mut light = Slider::new(13, 6).tick(6);
//! assert!(light.key(Key::Right));
//! assert_eq!(light.at(), 7);
//! light.set(99);
//! assert_eq!(light.at(), 12, "the last stop");
//! ```

use crate::hit::Pointer;
use crate::key::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slider {
    at: usize,
    stops: usize,
    tick: Option<usize>,
}

impl Slider {
    /// `stops` places, from 0, set at `at`.
    pub fn new(stops: usize, at: usize) -> Slider {
        let stops = stops.max(1);
        Slider {
            at: at.min(stops - 1),
            stops,
            tick: None,
        }
    }

    /// A tick on the track at stop `i`: zero, or the default.
    pub fn tick(self, i: usize) -> Slider {
        Slider {
            tick: Some(i.min(self.stops - 1)),
            ..self
        }
    }

    /// The stop it is set to.
    pub fn at(&self) -> usize {
        self.at
    }

    pub fn stops(&self) -> usize {
        self.stops
    }

    pub(crate) fn ticked(&self) -> Option<usize> {
        self.tick
    }

    /// Sets it to stop `i`, or the last.
    pub fn set(&mut self, i: usize) {
        self.at = i.min(self.stops - 1);
    }

    /// One stop up or down. False at the end.
    pub fn step(&mut self, up: bool) -> bool {
        let was = self.at;
        self.set(if up {
            self.at + 1
        } else {
            self.at.saturating_sub(1)
        });
        self.at != was
    }

    /// Left and Right step it. True when it moved.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Left => self.step(false),
            Key::Right => self.step(true),
            _ => false,
        }
    }

    /// Sets it to the stop nearest a pointer press on the track it was
    /// drawn as. True when it moved.
    pub fn point(&mut self, e: &Pointer) -> bool {
        let was = self.at;
        let last = (self.stops - 1) as f32;
        self.set((e.fraction() * last).round() as usize);
        self.at != was
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit::{PointerKind, Target};
    use gh0st_ui::Rect;

    fn press(x: i32) -> Pointer {
        Pointer {
            kind: PointerKind::Press,
            x,
            y: 0,
            target: Some(Target::Raw(1)),
            from: (x, 0),
            touch: false,
            rect: Rect::new(10, 0, 121, 20),
        }
    }

    #[test]
    fn a_press_picks_the_nearest_stop() {
        let mut s = Slider::new(13, 6);
        assert!(!s.point(&press(70)), "the middle is where it is");
        assert!(s.point(&press(10)));
        assert_eq!(s.at(), 0);
        s.point(&press(130));
        assert_eq!(s.at(), 12);
        s.point(&press(24));
        assert_eq!(s.at(), 1, "1.4 stops in is the first");
        assert!(s.step(false));
        assert!(!s.step(false), "it stops at the end");
    }
}
