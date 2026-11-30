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
