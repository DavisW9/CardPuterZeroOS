//! Built-in symbols: Lucide outlines rasterized by `build.rs` into 8-bit alpha
//! masks at five sizes, and the mark at a sixth. They take any colour at
//! draw time.

use crate::canvas::Canvas;
use crate::color::Color;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IconSize {
    /// A top-bar slot.
    Tiny = 12,
    Small = 14,
    /// On a list-row badge.
    Bar = 16,
    /// On a grid badge. Lucide fills more of its box than app PNGs do, so
    /// this size makes a symbol read as large as their art.
    Medium = 26,
    Large = 36,
    /// The mark alone, on the boot splash.
    Splash = 60,
}

#[derive(Clone, Copy)]
pub struct Mask {
    pub size: i32,
    data: &'static [u8],
}

pub fn icon(name: &str, size: IconSize) -> Option<Mask> {
    let (off, s) = icon_slot(name, size as u16)?;
    let n = s as usize * s as usize;
    Some(Mask {
        size: s as i32,
        data: &ICON_BITS[off..off + n],
    })
}

impl Mask {
    pub fn draw(&self, c: &mut Canvas, x: i32, y: i32, color: Color) {
        c.mask8(x, y, self.size, self.size, self.data, color);
    }

    /// The first and one past the last row with ink, for centring by what
    /// shows rather than by the box.
    pub fn ink_rows(&self) -> (i32, i32) {
        let n = self.size as usize;
        let inked = |y: &usize| self.data[y * n..(y + 1) * n].iter().any(|&a| a > 0);
        let top = (0..n).find(inked).unwrap_or(0);
        let bottom = (0..n).rev().find(inked).map_or(0, |y| y + 1);
        (top as i32, bottom as i32)
    }
}

/// Draws a named icon, or nothing if it is not baked. Returns its size.
pub fn draw(c: &mut Canvas, name: &str, size: IconSize, x: i32, y: i32, color: Color) -> i32 {
    match icon(name, size) {
        Some(m) => {
            m.draw(c, x, y, color);
            m.size
        }
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_baked_at_every_size() {
        for name in ICON_NAMES {
            for s in [
                IconSize::Tiny,
                IconSize::Small,
                IconSize::Bar,
                IconSize::Medium,
                IconSize::Large,
            ] {
                let m = icon(name, s).unwrap();
                assert!(m.data.iter().any(|&a| a > 0), "{name} at {s:?} is blank");
            }
        }
    }

    #[test]
    fn the_mark_alone_is_baked_for_the_splash() {
        let m = icon(crate::widgets::LOGO, IconSize::Splash).unwrap();
        assert_eq!(m.size, 60);
        assert!(icon("check", IconSize::Splash).is_none());
    }
}
