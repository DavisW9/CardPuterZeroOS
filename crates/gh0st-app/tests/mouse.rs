//! A mouse: the cursor follows it over the frame without redrawing the
//! page, a key hides it, a drag reaches the page only while the button is
//! down, and a still mouse costs nothing.

use gh0st_app::Slider;
use gh0st_app::gfx::Rect;
use gh0st_app::prelude::*;
use gh0st_app::testing::Driver;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const KNOB: u32 = 1;

#[derive(Default)]
struct Seen {
    kinds: RefCell<Vec<PointerKind>>,
    draws: Cell<u32>,
    at: Cell<usize>,
}

struct Dial {
    s: Slider,
    seen: Rc<Seen>,
}

impl Page for Dial {
    fn title(&self) -> &str {
        "Dial"
    }

    fn pointer(&mut self, e: &Pointer, _: &mut Cx) -> bool {
        if e.target != Some(Target::Raw(KNOB)) {
            return false;
        }
        self.seen.kinds.borrow_mut().push(e.kind);
        if matches!(e.kind, PointerKind::Press | PointerKind::Move) {
            self.s.point(e);
            self.seen.at.set(self.s.at());
        }
        true
    }

    fn draw(&self, ui: &mut Ui) {
        self.seen.draws.set(self.seen.draws.get() + 1);
        let a = ui.area();
        let ink = ui.theme().c.accent;
        ui.slider(Rect::new(a.x + 20, a.y + 30, 121, 20), &self.s, ink, KNOB);
    }
}

fn dial() -> (Driver, Rc<Seen>, Rect) {
    let seen = Rc::new(Seen::default());
    let mut d = Driver::new(Dial {
        s: Slider::new(13, 6),
        seen: seen.clone(),
    });
    let r = d
        .hits()
        .iter()
        .find(|(_, t)| *t == Target::Raw(KNOB))
        .map(|(r, _)| *r)
        .expect("the slider marks its track");
    (d, seen, r)
}

fn shows_cursor_at(d: &mut Driver, x: i32, y: i32) -> bool {
    let c = d.frame();
    let edge = gh0st_app::gfx::theme::CURSOR_EDGE;
    let fill = gh0st_app::gfx::theme::CURSOR_FILL;
    c.get(x, y) == edge && c.get(x + 1, y + 3) == fill
}

#[test]
fn the_cursor_shows_once_a_mouse_moves_and_a_key_hides_it() {
    let (mut d, _, _) = dial();
    let (x, y) = (200, 100);
    let without = d.frame().clone();
    assert!(!shows_cursor_at(&mut d, x, y), "no cursor before a mouse");
    d.move_to(x, y);
    assert!(shows_cursor_at(&mut d, x, y));
    d.keys("right");
    assert!(!shows_cursor_at(&mut d, x, y));
    d.keys("left");
    assert_eq!(
        d.frame().pixels(),
        without.pixels(),
        "what was under it comes back"
    );
}

#[test]
fn moving_the_cursor_redraws_no_page() {
    let (mut d, seen, _) = dial();
    d.wait(100);
    let draws = seen.draws.get();
    let frames = d.frames();
    d.move_to(200, 100).wait(100);
    d.move_to(210, 104).wait(100);
    assert_eq!(seen.draws.get(), draws, "the page is not drawn again");
    assert_eq!(d.frames(), frames + 2, "the cursor moved twice");
    assert!(seen.kinds.borrow().is_empty(), "bare motion is not a drag");
}

#[test]
fn a_drag_moves_the_slider_while_the_button_is_down() {
    let (mut d, seen, r) = dial();
    let y = r.y + r.h / 2;
    d.press(r.x + 60, y);
    d.move_to(r.x, y);
    assert_eq!(seen.at.get(), 0);
    // Off the track it stays on it: the far end.
    d.move_to(r.right() + 40, y + 30);
    assert_eq!(seen.at.get(), 12);
    d.release(r.right() + 40, y + 30);
    d.move_to(r.x, y);
    assert_eq!(seen.at.get(), 12, "after the release motion is no drag");
    assert_eq!(
        *seen.kinds.borrow(),
        [PointerKind::Press, PointerKind::Move, PointerKind::Move,],
        "the release lands off the track, where nothing is marked"
    );
}

#[test]
fn a_script_drags_too() {
    let (mut d, seen, r) = dial();
    let y = r.y + r.h / 2;
    d.keys(&format!(
        "press {} {y}\nmove {} {y}\nrelease {} {y}",
        r.x + 60,
        r.x,
        r.x
    ));
    assert_eq!(seen.at.get(), 0);
    assert_eq!(
        *seen.kinds.borrow(),
        [PointerKind::Press, PointerKind::Move, PointerKind::Release]
    );
    assert!(shows_cursor_at(&mut d, r.x, y));
}

#[test]
fn a_still_mouse_wakes_nothing() {
    let (mut d, _, _) = dial();
    d.wait(100);
    let idle = d.idle_wakes(120_000);
    d.move_to(200, 100);
    // The cursor's one frame, then quiet.
    d.idle_wakes(100);
    assert_eq!(d.idle_wakes(120_000), idle);
    assert!(!d.frame_due());
}

#[test]
fn a_click_on_a_chip_leaves_the_cursor() {
    let (mut d, _, _) = dial();
    let hits = d.hits();
    let (r, _) = hits
        .iter()
        .find(|(_, t)| *t == Target::Chip(8))
        .expect("the menu chip");
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    d.keys(&format!("click {x} {y}"));
    assert!(d.menu_open());
    assert!(
        shows_cursor_at(&mut d, x, y),
        "the keys a click presses are not the keyboard's"
    );
}
