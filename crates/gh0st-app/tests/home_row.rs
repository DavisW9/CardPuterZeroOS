//! The menu's Home row: a finger or a mouse past an app's first page has
//! no bar icon to go home by, so the menu asks the shell.

use gh0st_app::prelude::*;
use gh0st_app::testing::Driver;

struct Plain;

impl Page for Plain {
    fn title(&self) -> &str {
        "Plain"
    }

    fn draw(&self, ui: &mut Ui) {
        ui.text("Nothing here");
    }
}

/// The open menu's rows, top to bottom.
fn rows(d: &mut Driver) -> Vec<(i32, i32)> {
    d.hits()
        .into_iter()
        .filter_map(|(r, t)| match t {
            Target::Row { list: u8::MAX, .. } => Some((r.x + r.w / 2, r.y + r.h / 2)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shell_that_takes_home_gets_a_home_row_between_help_and_close_app() {
    let mut d = Driver::new(Plain);
    d.listen().shell_hello(&["5", "pointer", "home"]);
    d.keys("8");
    assert_eq!(rows(&mut d).len(), 3, "Help, Home, Close app");
    d.heard();
    // Enter on Home: no second press, the menu shuts, the shell hears it.
    d.keys("down\nenter");
    assert!(!d.menu_open());
    assert!(!d.quit());
    let heard = d.heard();
    assert!(heard.contains(&"home".to_string()), "{heard:?}");
}

#[test]
fn a_finger_picks_home() {
    let mut d = Driver::new(Plain);
    d.listen().shell_hello(&["5", "pointer", "home"]);
    d.keys("8");
    let (x, y) = rows(&mut d)[1];
    d.heard();
    let (x, y) = (x.to_string(), y.to_string());
    d.shell_pointer(&["press", &x, &y, "touch"]);
    d.shell_pointer(&["release", &x, &y]);
    assert!(!d.menu_open());
    let heard = d.heard();
    assert!(heard.contains(&"home".to_string()), "{heard:?}");
}

#[test]
fn no_shell_or_one_from_before_gets_no_home_row() {
    let mut alone = Driver::new(Plain);
    alone.keys("8");
    assert_eq!(rows(&mut alone).len(), 2, "Help, Close app");
    let mut old = Driver::new(Plain);
    old.listen().shell_hello(&["5", "bar", "pointer"]);
    old.keys("8");
    assert_eq!(rows(&mut old).len(), 2, "it would ignore the verb");
    // The shell went: the row goes with it.
    let mut d = Driver::new(Plain);
    d.listen().shell_hello(&["5", "home"]);
    d.shell_gone();
    d.keys("8");
    assert_eq!(rows(&mut d).len(), 2);
}
