//! `Page::uncovered`, and `resume`, its name before SDK v1.

use gh0st_app::prelude::*;
use gh0st_app::testing::Driver;
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<&'static str>>>;

/// Enter opens a page over it; Esc closes that one.
struct Over;

impl Page for Over {
    fn title(&self) -> &str {
        "Over"
    }
    fn draw(&self, _: &mut Ui) {}
}

fn open_and_close<P: Page + 'static>(page: P) {
    let mut d = Driver::new(page);
    d.keys("enter");
    assert_eq!(d.depth(), 2);
    d.keys("esc");
    assert_eq!(d.depth(), 1);
}

struct New(Log);

impl Page for New {
    fn title(&self) -> &str {
        "New"
    }
    fn draw(&self, _: &mut Ui) {}
    fn key(&mut self, key: Key, cx: &mut Cx) {
        if key == Key::Enter {
            cx.push(Over);
        }
    }
    fn uncovered(&mut self, _: &mut Cx) {
        self.0.borrow_mut().push("uncovered");
    }
}

#[test]
fn a_page_hears_uncovered_when_the_page_above_closes() {
    let log = Log::default();
    open_and_close(New(log.clone()));
    assert_eq!(*log.borrow(), ["uncovered"]);
}

struct Old(Log);

impl Page for Old {
    fn title(&self) -> &str {
        "Old"
    }
    fn draw(&self, _: &mut Ui) {}
    fn key(&mut self, key: Key, cx: &mut Cx) {
        if key == Key::Enter {
            cx.push(Over);
        }
    }
    fn resume(&mut self, _: &mut Cx) {
        self.0.borrow_mut().push("resume");
    }
}

#[test]
fn a_page_that_overrides_only_resume_still_hears_it() {
    let log = Log::default();
    open_and_close(Old(log.clone()));
    assert_eq!(*log.borrow(), ["resume"]);
}

struct Both(Log);

impl Page for Both {
    fn title(&self) -> &str {
        "Both"
    }
    fn draw(&self, _: &mut Ui) {}
    fn key(&mut self, key: Key, cx: &mut Cx) {
        if key == Key::Enter {
            cx.push(Over);
        }
    }
    fn uncovered(&mut self, _: &mut Cx) {
        self.0.borrow_mut().push("uncovered");
    }
    fn resume(&mut self, _: &mut Cx) {
        self.0.borrow_mut().push("resume");
    }
}

#[test]
fn with_both_only_uncovered_runs() {
    let log = Log::default();
    open_and_close(Both(log.clone()));
    assert_eq!(*log.borrow(), ["uncovered"]);
}

#[test]
fn a_dialog_closing_is_not_uncovered() {
    struct Asks(Log);
    impl Page for Asks {
        fn title(&self) -> &str {
            "Asks"
        }
        fn draw(&self, _: &mut Ui) {}
        fn key(&mut self, key: Key, cx: &mut Cx) {
            if key == Key::Enter {
                cx.ask(1, Dialog::confirm("Delete?", "It can't come back."));
            }
        }
        fn covered(&mut self, _: &mut Cx) {
            self.0.borrow_mut().push("covered");
        }
        fn uncovered(&mut self, _: &mut Cx) {
            self.0.borrow_mut().push("uncovered");
        }
        fn answer(&mut self, _: u32, _: Answer, _: &mut Cx) {
            self.0.borrow_mut().push("answer");
        }
    }
    let log = Log::default();
    let mut d = Driver::new(Asks(log.clone()));
    d.keys("enter\nesc");
    assert_eq!(*log.borrow(), ["covered", "answer"]);
}
