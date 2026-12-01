//! A pointer on Settings' rows: a click opens one, the wheel moves the
//! selection, as on any SDK list.

use gh0st_app::Target;
use gh0st_app::testing::Driver;
use gh0st_settings::app::Settings;

mod common;

/// The centre of row `i` on screen, and the selection it was drawn with.
fn row(d: &mut Driver, i: usize) -> (i32, i32, usize) {
    d.hits()
        .into_iter()
        .find_map(|(r, t)| match t {
            Target::Row { i: j, at, .. } if j == i => Some((r.x + r.w / 2, r.y + r.h / 2, at)),
            _ => None,
        })
        .expect("the row is on screen")
}

#[test]
fn a_click_opens_a_row_and_the_wheel_moves_the_selection() {
    common::stub_tools();
    let mut d = Driver::new(Settings::new());
    d.jobs(5000);
    // Wi-Fi, Hotspot, Network, Bluetooth, then Display.
    let (x, y, at) = row(&mut d, 4);
    assert_eq!(at, 0);
    d.click(x, y);
    assert_eq!(d.title(), "Display");
    d.keys("esc");
    let (x, y, at) = row(&mut d, 4);
    assert_eq!(at, 4, "the first page keeps its selection");
    d.wheel(x, y, -3);
    assert_eq!(row(&mut d, 0).2, 1);
}

/// Where the screen has room, About's row shows the system under the
/// page. PgDn twice reaches it.
#[test]
fn a_taller_screen_shows_the_selected_row_s_detail() {
    common::stub_tools();
    let mut d = Driver::sized(Settings::new(), 320, 240);
    d.jobs(5000);
    let strip = |d: &mut Driver| {
        let c = d.frame();
        (180..200)
            .flat_map(|y| (0..320).map(move |x| (x, y)))
            .map(|(x, y)| c.get(x, y))
            .collect::<Vec<_>>()
    };
    let display = strip(&mut d);
    d.keys("pagedown\npagedown");
    assert_eq!(d.title(), "Settings");
    assert_eq!(d.lint(), Vec::<String>::new(), "the panel keeps the rules");
    assert_ne!(strip(&mut d), display, "About's detail is drawn");
}

/// A finger's tap: the shell's `pointer` messages, the press marked `touch`.
fn tap(d: &mut Driver, x: i32, y: i32) {
    let (x, y) = (x.to_string(), y.to_string());
    d.shell_pointer(&["press", &x, &y, "touch"]);
    d.shell_pointer(&["release", &x, &y]);
}

fn spot(d: &mut Driver, want: impl Fn(Target) -> bool) -> Option<(i32, i32)> {
    d.hits()
        .into_iter()
        .find(|(_, t)| want(*t))
        .map(|(r, _)| (r.x + r.w / 2, r.y + r.h / 2))
}

/// The menu's rows on screen, top to bottom.
fn menu_rows(d: &mut Driver) -> Vec<(i32, i32)> {
    let mut rows: Vec<(i32, i32)> = d
        .hits()
        .into_iter()
        .filter(|(_, t)| matches!(t, Target::Row { .. }))
        .map(|(r, _)| (r.x + r.w / 2, r.y + r.h / 2))
        .collect();
    rows.sort_by_key(|r| r.1);
    rows
}

/// With no key at all: into a page, back by the bar's arrow, the menu by
/// its chip, Help and out of it, then Close app.
#[test]
fn a_finger_alone_goes_in_back_through_the_menu_and_closes_the_app() {
    common::stub_tools();
    // KEY_ESC is 1: what the bar's back arrow presses.
    let back = |d: &mut Driver| spot(d, |t| t == Target::Key(1));
    let mut d = Driver::new(Settings::new());
    d.jobs(5000);
    assert_eq!(back(&mut d), None, "the first page leads with its icon");
    let (x, y, _) = row(&mut d, 4);
    tap(&mut d, x, y);
    assert_eq!(d.title(), "Display");
    let (x, y) = back(&mut d).expect("a page inside Settings can go back");
    tap(&mut d, x, y);
    assert_eq!(d.title(), "Settings");
    assert_eq!(back(&mut d), None);
    // The menu, and its arrow closes it.
    let (x, y) = spot(&mut d, |t| t == Target::Chip(8)).unwrap();
    tap(&mut d, x, y);
    assert!(d.menu_open());
    let (x, y) = back(&mut d).expect("Esc closes the menu, so the arrow shows");
    tap(&mut d, x, y);
    assert!(!d.menu_open());
    // Help is the row before the last. The arrow goes back to the menu.
    let (x, y) = spot(&mut d, |t| t == Target::Chip(8)).unwrap();
    tap(&mut d, x, y);
    let rows = menu_rows(&mut d);
    let (x, y) = rows[rows.len() - 2];
    tap(&mut d, x, y);
    assert!(!d.menu_open(), "Help is over the page");
    let (x, y) = back(&mut d).expect("Help shows the arrow too");
    tap(&mut d, x, y);
    assert!(d.menu_open(), "back from Help is the menu");
    // Close app asks first: a second tap says yes.
    let rows = menu_rows(&mut d);
    let (x, y) = rows[rows.len() - 1];
    tap(&mut d, x, y);
    assert!(!d.quit(), "it asks first");
    tap(&mut d, x, y);
    assert!(d.quit());
}
