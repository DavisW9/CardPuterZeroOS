//! How an app's screen fits a bigger one: a whole-number scale, as GNOME
//! scales, and the screen the app lays out in. The TV's windows, and any
//! display bigger than the panel, go through this one function.

/// The smallest screen an app lays out in: the CardputerZero's panel.
pub const MIN_W: u32 = 320;
pub const MIN_H: u32 = 170;

/// The scale a space takes, and the screen an app gets inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    pub scale: u32,
    /// The app's screen, in its own pixels: the space divided by `scale`.
    pub w: u32,
    pub h: u32,
}

/// `w` by `h` at `scale`, or with `None` the largest whole scale that
/// still leaves the panel's size. A scale too big for the space comes down
/// until the panel fits; a space smaller than the panel takes 1.
pub fn fit(w: u32, h: u32, scale: Option<u32>) -> Fit {
    let most = (w / MIN_W).min(h / MIN_H).max(1);
    let scale = scale.unwrap_or(most).clamp(1, most);
    Fit {
        scale,
        w: w / scale,
        h: h / scale,
    }
}

/// A scale setting as the config holds it: `auto`, or a whole number.
pub fn parse_scale(v: Option<&str>) -> Option<u32> {
    v.and_then(|v| v.parse().ok())
        .filter(|&s| (1..=8).contains(&s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_keeps_the_panel_and_a_smaller_scale_gives_room() {
        // A 720p window under a 32 px bar.
        assert_eq!(
            fit(1280, 688, None),
            Fit {
                scale: 4,
                w: 320,
                h: 172
            }
        );
        assert_eq!(
            fit(1280, 688, Some(2)),
            Fit {
                scale: 2,
                w: 640,
                h: 344
            }
        );
        assert_eq!(fit(1920, 1048, None).scale, 6);
        assert_eq!(fit(1280, 688, Some(9)).scale, 4, "too big comes down");
        assert_eq!(
            fit(320, 240, None),
            Fit {
                scale: 1,
                w: 320,
                h: 240
            }
        );
        assert_eq!(fit(200, 100, Some(3)).scale, 1);
        assert_eq!(parse_scale(Some("2")), Some(2));
        assert_eq!(parse_scale(Some("auto")), None);
    }
}
