//! Where the shell draws the top bar, the app sends what it shows and keeps
//! no clock or battery of its own.

use gh0st_app::prelude::*;
use gh0st_app::testing::Driver;

struct Rec {
    recording: bool,
    full: bool,
}

impl Page for Rec {
    fn title(&self) -> &str {
        "Voice"
    }

    fn icon(&self) -> &str {
        "mic"
    }

    fn status(&self) -> Option<(&str, Tone)> {
        self.recording.then_some(("REC", Tone::Critical))
    }

    fn bars(&self) -> Bars {
        if self.full { Bars::none() } else { Bars::top() }
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        match key {
            Key::Enter => self.recording = !self.recording,
            Key::Char('v') => self.full = !self.full,
            _ => {}
        }
    }

    fn draw(&self, ui: &mut Ui) {
        ui.text("Press Enter");
    }
}

fn rec() -> Driver {
    Driver::new(Rec {
        recording: false,
        full: false,
    })
}

fn bars(d: &mut Driver) -> Vec<String> {
    d.heard()
        .into_iter()
        .filter(|m| m.starts_with("bar"))
        .collect()
}

#[test]
fn the_app_tells_the_shell_its_bar_once_per_change() {
    let mut d = rec();
    d.listen().shell_hello(&["4", "bar"]);
    d.frame();
    assert_eq!(bars(&mut d), ["bar 1 mic Voice   info 0 0 0"]);
    d.frame();
    assert!(bars(&mut d).is_empty(), "the same bar again sends nothing");
    d.keys("enter").frame();
    assert_eq!(bars(&mut d), ["bar 1 mic Voice  REC critical 0 0 0"]);
    d.keys("v").frame();
    assert_eq!(bars(&mut d), ["bar 0"], "a page without the bar says so");
}

#[test]
fn an_older_shell_or_none_gets_the_bar_drawn_in_the_app() {
    let mut d = rec();
    d.listen().shell_hello(&["3"]);
    d.frame();
    assert!(bars(&mut d).is_empty());
}

#[test]
fn with_the_shell_drawing_it_an_idle_app_never_wakes() {
    let mut own = rec();
    assert!(own.idle_wakes(5 * 60_000) >= 5, "its own clock ticks");
    let mut d = rec();
    d.listen().shell_hello(&["4", "bar"]);
    d.frame();
    assert_eq!(d.idle_wakes(5 * 60_000), 0);
    d.shell_gone();
    assert!(d.idle_wakes(5 * 60_000) >= 5, "alone again, it keeps time");
}
