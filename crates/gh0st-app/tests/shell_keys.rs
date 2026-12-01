//! Keys the shell types: under a shell that offers `keys` the app reads no
//! keyboard, so no other program reads what is typed into it, and every key
//! comes over the link instead.

use gh0st_app::prelude::*;
use gh0st_app::testing::Driver;
use std::cell::RefCell;
use std::rc::Rc;

struct Typed {
    got: Rc<RefCell<String>>,
}

impl Page for Typed {
    fn title(&self) -> &str {
        "Typed"
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        if let Key::Char(c) = key {
            self.got.borrow_mut().push(c);
        }
    }

    fn draw(&self, ui: &mut Ui) {
        ui.text(&self.got.borrow());
    }
}

fn typed() -> (Driver, Rc<RefCell<String>>) {
    let got = Rc::new(RefCell::new(String::new()));
    (Driver::new(Typed { got: got.clone() }), got)
}

/// Evdev codes of two letters.
const H: u16 = 35;
const I: u16 = 23;

fn tap(d: &mut Driver, code: u16) {
    d.shell_key(code, 1).shell_key(code, 0);
}

#[test]
fn keys_the_shell_types_reach_the_page_as_the_keyboard_s_would() {
    let (mut d, got) = typed();
    d.listen().shell_hello(&["5", "keys"]);
    tap(&mut d, H);
    tap(&mut d, I);
    assert_eq!(*got.borrow(), "hi");
}

#[test]
fn a_shell_that_offers_no_keys_types_nothing() {
    let (mut d, got) = typed();
    d.listen().shell_hello(&["5", "bar"]);
    tap(&mut d, H);
    assert_eq!(*got.borrow(), "", "a key it never offered is no key");
    // Nor once the shell is gone.
    let (mut d, got) = typed();
    d.listen().shell_hello(&["5", "keys"]).shell_gone();
    tap(&mut d, H);
    assert_eq!(*got.borrow(), "");
}

#[test]
fn a_paused_app_hears_no_key() {
    let (mut d, got) = typed();
    d.listen().shell_hello(&["5", "keys"]);
    d.pause();
    tap(&mut d, H);
    d.resume();
    tap(&mut d, I);
    assert_eq!(*got.borrow(), "i");
}
