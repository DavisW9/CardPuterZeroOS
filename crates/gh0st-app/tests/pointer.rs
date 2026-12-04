//! A pointer acts where it lands, as the keys for that spot would: rows,
//! tiles, chips, the menu and a page's own spots.

use gh0st_app::gfx::Rect;
use gh0st_app::gfx::widgets::{AppItem, Visual};
use gh0st_app::prelude::*;
use gh0st_app::testing::Driver;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

const FIND: u32 = 1;

struct Names {
    list: List,
    log: Log,
    at: Rc<Cell<usize>>,
}

impl Page for Names {
    fn title(&self) -> &str {
        "Names"
    }

    fn bars(&self) -> Bars {
        Bars::top()
            .chip(5, Chip::new("minus", "Less"))
            .chip(7, Chip::new("trash-2", "Wipe").danger().hold())
    }

    fn commands(&self, c: &mut Commands) {
        c.add(Command::action(FIND, "Find").chip(6, "search", "Find"));
    }

    fn command(&mut self, id: u32, _: Step, _: &mut Cx) {
        self.log.borrow_mut().push(format!("command {id}"));
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        match self.list.key(key) {
            Some(Action::Open(i)) => self.log.borrow_mut().push(format!("open {i}")),
            _ if matches!(key, Key::Soft(_)) => self.log.borrow_mut().push(format!("{key:?}")),
            _ => {}
        }
        self.at.set(self.list.selected());
    }

    fn draw(&self, ui: &mut Ui) {
        let rows: Vec<Row> = (0..30).map(|i| Row::text(NAMES[i % NAMES.len()])).collect();
        ui.list(&self.list, &rows);
    }
}

const NAMES: &[&str] = &["Ada", "Bo", "Cy", "Di", "Ed", "Flo"];

fn names() -> (Driver, Log, Rc<Cell<usize>>) {
    let log = Log::default();
    let at = Rc::new(Cell::new(0));
    let d = Driver::new(Names {
        list: List::stopping(),
        log: log.clone(),
        at: at.clone(),
    });
    (d, log, at)
}

fn centre(r: Rect) -> (i32, i32) {
    (r.x + r.w / 2, r.y + r.h / 2)
}

fn spot(d: &mut Driver, want: impl Fn(Target) -> bool) -> (i32, i32) {
    let hits = d.hits();
    let (r, _) = hits
        .iter()
        .find(|(_, t)| want(*t))
        .expect("the frame marks it");
    centre(*r)
}

#[test]
fn a_row_clicked_is_picked_then_opened() {
    let (mut d, log, at) = names();
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 3, .. }));
    d.press(x, y);
    assert_eq!(at.get(), 3, "the press selects it");
    assert!(log.borrow().is_empty(), "and opens nothing yet");
    d.release(x, y);
    assert_eq!(*log.borrow(), ["open 3"]);
}

#[test]
fn a_release_elsewhere_opens_nothing() {
    let (mut d, log, _) = names();
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 2, .. }));
    let (x2, y2) = spot(&mut d, |t| matches!(t, Target::Row { i: 0, .. }));
    d.press(x, y).release(x2, y2);
    assert!(log.borrow().is_empty());
}

#[test]
fn a_cancel_drops_the_press_with_no_click() {
    let (mut d, log, at) = names();
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 3, .. }));
    d.press(x, y);
    assert_eq!(at.get(), 3);
    // The mouse is pulled out, then a release comes from nowhere.
    d.keys("cancel");
    d.release(x, y);
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    // A hold chip lets go, short of its hold.
    let (x, y) = spot(&mut d, |t| t == Target::Chip(7));
    d.press(x, y).wait(300).keys("cancel").wait(1000);
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
}

#[test]
fn the_shells_pointer_messages_act_as_a_mouse_would() {
    let (mut d, log, at) = names();
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 3, .. }));
    let (x, y) = (x.to_string(), y.to_string());
    d.shell_pointer(&["move", &x, &y]);
    assert_eq!(at.get(), 0, "bare motion does nothing");
    d.shell_pointer(&["press", &x, &y]);
    assert_eq!(at.get(), 3);
    d.shell_pointer(&["release", &x, &y]);
    assert_eq!(*log.borrow(), ["open 3"]);
    d.shell_pointer(&["wheel", &x, &y, "2"]);
    assert_eq!(at.get(), 5);
    d.shell_pointer(&["wheel", &x, &y]);
    assert_eq!(at.get(), 5, "a wheel with no notches is no message");
    d.shell_pointer(&["press", &x, &y])
        .shell_pointer(&["cancel", &x, &y]);
    d.shell_pointer(&["release", &x, &y]);
    assert_eq!(*log.borrow(), ["open 3"], "a cancel clicks nothing");
}

#[test]
fn the_wheel_moves_as_up_and_down() {
    let (mut d, _, at) = names();
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 0, .. }));
    d.wheel(x, y, 4);
    assert_eq!(at.get(), 4);
    d.wheel(x, y, -1);
    assert_eq!(at.get(), 3);
}

#[test]
fn the_wheel_stops_at_a_list_s_ends_and_a_menu_s() {
    // A list that wraps on the arrows: the wheel still stops.
    let log = Log::default();
    let at = Rc::new(Cell::new(0));
    let mut d = Driver::new(Names {
        list: List::new(),
        log: log.clone(),
        at: at.clone(),
    });
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 0, .. }));
    d.wheel(x, y, -3);
    assert_eq!(at.get(), 0, "no wrap to the last row");
    d.wheel(x, y, 16).wheel(x, y, 16);
    assert_eq!(at.get(), 29, "no wrap past the last row either");
    d.keys(&format!("rclick {x} {y}"));
    assert!(d.menu_open());
    d.wheel(x, y, -3);
    d.keys("enter");
    assert!(
        log.borrow().iter().any(|l| l == "command 1"),
        "the first row still selected: {:?}",
        log.borrow()
    );
}

#[test]
fn chips_run_as_their_keys_and_a_hold_chip_wants_a_hold() {
    let (mut d, log, _) = names();
    let (x, y) = spot(&mut d, |t| t == Target::Chip(5));
    d.click(x, y);
    let (x, y) = spot(&mut d, |t| t == Target::Chip(6));
    d.click(x, y);
    let (x, y) = spot(&mut d, |t| t == Target::Chip(7));
    d.click(x, y);
    assert_eq!(
        *log.borrow(),
        ["Soft(5)", &format!("command {FIND}")],
        "a click on a hold chip is too short"
    );
    d.press(x, y).wait(1000).release(x, y);
    assert_eq!(log.borrow().last().map(String::as_str), Some("Soft(7)"));
}

#[test]
fn the_menu_chip_opens_the_menu_and_a_press_off_it_closes_it() {
    let (mut d, _, _) = names();
    let (x, y) = spot(&mut d, |t| t == Target::Chip(8));
    d.click(x, y);
    assert!(d.menu_open());
    d.click(5, 30);
    assert!(!d.menu_open());
}

const SWATCH: u32 = 9;

struct Canvas {
    log: Log,
}

impl Page for Canvas {
    fn title(&self) -> &str {
        "Canvas"
    }

    fn pointer(&mut self, e: &Pointer, _: &mut Cx) -> bool {
        if e.target == Some(Target::Raw(SWATCH)) {
            let what = match e.kind {
                PointerKind::Press => "swatch",
                PointerKind::Release => "let go",
                PointerKind::Wheel(_) => "wheel",
                PointerKind::Move => "drag",
                PointerKind::Cancel => "cancel",
                _ => "other",
            };
            self.log
                .borrow_mut()
                .push(format!("{what} at {},{}", e.x, e.y));
            return true;
        }
        false
    }

    fn draw(&self, ui: &mut Ui) {
        let a = ui.area();
        let r = Rect::new(a.x + 10, a.y + 10, 40, 40);
        let accent = ui.theme().c.accent;
        ui.canvas().fill(r, accent);
        ui.hit(r, Target::Raw(SWATCH));
    }
}

#[test]
fn a_page_hears_its_own_spots() {
    let log = Log::default();
    let mut d = Driver::new(Canvas { log: log.clone() });
    let (x, y) = spot(&mut d, |t| t == Target::Raw(SWATCH));
    d.click(x, y);
    assert_eq!(
        *log.borrow(),
        [format!("swatch at {x},{y}"), format!("let go at {x},{y}")]
    );
}

struct Shelf {
    grid: Grid,
    log: Log,
}

impl Page for Shelf {
    fn title(&self) -> &str {
        "Shelf"
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        if let Some(i) = self.grid.key(key) {
            self.log.borrow_mut().push(format!("open {i}"));
        }
    }

    fn draw(&self, ui: &mut Ui) {
        let tint = ui.theme().c.tints[0];
        let items: Vec<AppItem> = NAMES
            .iter()
            .map(|n| AppItem {
                label: n,
                note: "",
                visual: Visual::Letter { ch: 'A', tint },
                pinned: false,
                count: 0,
                tag: None,
            })
            .collect();
        ui.tiles(&self.grid, &items);
    }
}

#[test]
fn a_tile_clicked_opens() {
    let log = Log::default();
    let mut d = Driver::new(Shelf {
        grid: Grid::new(),
        log: log.clone(),
    });
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Cell { i: 5, .. }));
    d.click(x, y);
    assert_eq!(*log.borrow(), ["open 5"]);
}

struct Files {
    list: List,
}

impl Page for Files {
    fn title(&self) -> &str {
        "Files"
    }

    fn key(&mut self, key: Key, cx: &mut Cx) {
        if key == Key::Delete {
            cx.ask(1, Dialog::confirm("Delete?", "It can't be undone."));
        }
        self.list.key(key);
    }

    fn detail(&self) -> Vec<(&str, String)> {
        vec![
            ("Name", NAMES[self.list.selected()].to_string()),
            ("Size", "3.4 MB".into()),
        ]
    }

    fn draw(&self, ui: &mut Ui) {
        let rows: Vec<Row> = NAMES.iter().map(|n| Row::text(n)).collect();
        ui.list(&self.list, &rows);
    }
}

#[test]
fn the_detail_panel_shows_only_where_there_is_room() {
    let page = || Files { list: List::new() };
    let lowest_row = |d: &mut Driver| {
        d.hits()
            .iter()
            .filter(|(_, t)| matches!(t, Target::Row { .. }))
            .map(|(r, _)| r.bottom())
            .max()
            .unwrap_or(0)
    };
    let mut panel = Driver::sized(page(), 320, 170);
    let mut tall = Driver::sized(page(), 320, 240);
    let (p, t) = (lowest_row(&mut panel), lowest_row(&mut tall));
    assert!(t > p, "the tall screen still shows more of the list");
    assert!(panel.lint().is_empty() && tall.lint().is_empty());
    assert!(
        t < 240 - 34 - 2 * 18,
        "and keeps two lines under it for the detail: {t}"
    );
}

#[test]
fn a_dialog_covers_the_list_over_a_detail_panel() {
    let mut d = Driver::sized(Files { list: List::new() }, 320, 240);
    let rows = |d: &mut Driver| -> Vec<u16> {
        let c = d.frame();
        (60..120)
            .flat_map(|y| (0..320).map(move |x| (x, y)))
            .map(|(x, y)| c.get(x, y))
            .collect()
    };
    let page = rows(&mut d);
    d.keys("delete");
    assert!(d.dialog().is_some());
    assert!(
        rows(&mut d) != page,
        "the card and the dim are over the rows"
    );
}

const SAVE: u32 = 3;

struct Split {
    left: List,
    right: List,
    log: Log,
}

impl Page for Split {
    fn title(&self) -> &str {
        "Split"
    }

    fn command(&mut self, id: u32, _: Step, _: &mut Cx) {
        self.log.borrow_mut().push(format!("command {id}"));
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        if let Some(Action::Open(i)) = self.left.key(key) {
            self.log.borrow_mut().push(format!("left {i}"));
        }
    }

    fn draw(&self, ui: &mut Ui) {
        ui.keys(&[
            KeyHint::new("Enter", "open"),
            KeyHint::new("s", "save").runs(SAVE),
        ]);
        ui.columns(&[Size::Share(2), Size::Px(100)], |ui, i| {
            let rows: Vec<Row> = NAMES.iter().map(|n| Row::text(n)).collect();
            ui.list(if i == 0 { &self.left } else { &self.right }, &rows);
        });
    }
}

#[test]
fn columns_split_the_rest_and_keys_run_their_commands() {
    let log = Log::default();
    let mut d = Driver::new(Split {
        left: List::new(),
        right: List::new(),
        log: log.clone(),
    });
    let hits = d.hits();
    let rows = |list| {
        hits.iter()
            .filter(|(_, t)| matches!(t, Target::Row { list: l, .. } if *l == list))
            .map(|(r, _)| *r)
            .collect::<Vec<Rect>>()
    };
    let (left, right) = (rows(0), rows(1));
    assert!(!left.is_empty() && !right.is_empty(), "{hits:?}");
    assert!(left[0].right() <= right[0].x, "side by side");
    assert!(right[0].w < 100 && left[0].w > right[0].w);
    let (x, y) = spot(&mut d, |t| t == Target::Command(SAVE));
    d.click(x, y);
    let (x, y) = centre(left[1]);
    d.click(x, y);
    assert_eq!(*log.borrow(), [format!("command {SAVE}"), "left 1".into()]);
    assert!(d.lint().is_empty());
}

struct Empty {
    log: Log,
}

impl Page for Empty {
    fn title(&self) -> &str {
        "Empty"
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        self.log.borrow_mut().push(format!("{key:?}"));
    }

    fn draw(&self, ui: &mut Ui) {
        ui.keys(&[
            KeyHint::new("Tab", "next"),
            KeyHint::new("f x", "move"),
            KeyHint::new("Fn h", "help"),
        ]);
        ui.notice(
            "wifi-off",
            None,
            "No networks",
            "",
            &[("Enter", "scan"), ("Fn\u{a0}Esc", "quit")],
        );
    }
}

#[test]
fn a_printed_key_is_pressed_as_its_key() {
    let log = Log::default();
    let mut d = Driver::new(Empty { log: log.clone() });
    let keys: Vec<Target> = d
        .hits()
        .iter()
        .map(|(_, t)| *t)
        .filter(|t| matches!(t, Target::Key(_)))
        .collect();
    assert_eq!(
        keys.len(),
        4,
        "Tab, f, x and Enter, but no chord, nor the h of Fn h: {keys:?}"
    );
    for code in [28, 15, 33] {
        let (x, y) = spot(&mut d, |t| t == Target::Key(code));
        d.click(x, y);
    }
    assert_eq!(*log.borrow(), ["Enter", "Tab", "Up"]);
    assert!(d.lint().is_empty());
}

/// The menu's rows, as the frame marks them: list 255 is no page's.
fn menu_rows(d: &mut Driver) -> Vec<Rect> {
    d.hits()
        .iter()
        .filter(|(_, t)| matches!(t, Target::Row { list: 255, .. }))
        .map(|(r, _)| *r)
        .collect()
}

#[test]
fn the_right_button_opens_the_menu_as_8_does_on_what_it_is_on() {
    let (mut d, _, at) = names();
    d.keys("8");
    let panel = menu_rows(&mut d);
    d.keys("8");
    let row = d
        .hits()
        .iter()
        .find(|(_, t)| matches!(t, Target::Row { i: 1, .. }))
        .map(|h| h.0)
        .expect("row 1");
    let (x, y) = (row.x + 10, row.y + 2);
    d.keys(&format!("rclick {x} {y}"));
    assert!(d.menu_open());
    assert_eq!(at.get(), 1, "the row under it is the one the menu acts on");
    assert_eq!(menu_rows(&mut d), panel, "key 8's menu, where 8 puts it");
    assert!(d.lint().is_empty(), "{:?}", d.lint());
    // A second right click closes it, as 8 does.
    d.keys(&format!("rclick {x} {y}"));
    assert!(!d.menu_open());
    // The middle button is Esc: it closes it too.
    d.keys(&format!("rclick {x} {y}\nmclick {x} {y}"));
    assert!(!d.menu_open());
}

#[test]
fn a_finger_s_drag_steps_the_menu_and_clicks_nothing() {
    let (mut d, log, _) = names();
    d.keys("8");
    let at = |d: &mut Driver| {
        d.hits()
            .iter()
            .find_map(|(_, t)| match t {
                Target::Row { list: 255, at, .. } => Some(*at),
                _ => None,
            })
            .unwrap()
    };
    let (x, y) = centre(menu_rows(&mut d)[0]);
    let up = y - 2 * gh0st_app::gfx::theme::CARDPUTER.line_h - 1;
    d.keys(&format!("touch press {x} {y}\ntouch move {x} {up}"));
    assert_eq!(at(&mut d), 2, "two lines up, two rows on");
    d.keys(&format!("touch release {x} {up}"));
    assert!(d.menu_open(), "and the release runs nothing");
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
}

#[test]
fn a_menu_row_clicked_runs_from_8_or_the_right_button() {
    let (mut d, log, _) = names();
    let (x, y) = spot(&mut d, |t| t == Target::Chip(8));
    d.click(x, y);
    let rows = menu_rows(&mut d);
    assert_eq!(rows[0].x, 6, "key 8's menu is the panel it always was");
    // Find, Help, Close app: Find is the first.
    let (x, y) = centre(rows[0]);
    d.click(x, y);
    assert!(!d.menu_open());
    assert_eq!(*log.borrow(), [format!("command {FIND}")]);
    // The right button's menu runs a row the same way.
    d.keys("rclick 40 60");
    let (x, y) = centre(menu_rows(&mut d)[0]);
    d.click(x, y);
    assert_eq!(log.borrow().len(), 2);
}

const ASK: u32 = 4;

struct Asker {
    log: Log,
}

impl Page for Asker {
    fn title(&self) -> &str {
        "Asker"
    }

    fn key(&mut self, key: Key, cx: &mut Cx) {
        match key {
            Key::Char('d') => cx.ask(ASK, Dialog::confirm("Delete it?", "It goes.").yes("delete")),
            Key::Char('h') => cx.ask(
                ASK,
                Dialog::confirm("Erase all?", "All of it goes.")
                    .yes("erase")
                    .hold(),
            ),
            _ => {}
        }
    }

    fn answer(&mut self, _: u32, a: Answer, _: &mut Cx) {
        self.log.borrow_mut().push(format!("{a:?}"));
    }

    fn draw(&self, ui: &mut Ui) {
        ui.text("A page");
    }
}

#[test]
fn a_dialog_takes_clicks_on_its_keys_and_a_press_off_it_cancels() {
    let log = Log::default();
    let mut d = Driver::new(Asker { log: log.clone() });
    d.keys("d");
    let (x, y) = spot(&mut d, |t| t == Target::Key(28));
    d.click(x, y);
    assert_eq!(*log.borrow(), ["Yes(\"\")"], "Enter's pill says yes");
    d.keys("d");
    let (x, y) = spot(&mut d, |t| t == Target::Key(1));
    d.click(x, y);
    d.keys("d");
    // The card's own ground does nothing; off it, the dialog cancels.
    let card = d.hits()[0].0;
    d.click(card.x + 4, card.y + 4);
    assert_eq!(log.borrow().len(), 2, "{:?}", log.borrow());
    d.click(2, 30);
    assert_eq!(*log.borrow(), ["Yes(\"\")", "No", "No"]);
    // A held answer is never a click: off the card it cancels, and its chip
    // must be held.
    d.keys("h");
    let (x, y) = spot(&mut d, |t| t == Target::Chip(7));
    d.click(x, y);
    assert_eq!(log.borrow().len(), 3, "a click is too short to erase");
    d.press(x, y).wait(1500).release(x, y);
    assert_eq!(log.borrow().last().map(String::as_str), Some("Yes(\"\")"));
}

/// The rows of list 0 on screen: the first and how many.
fn shown(d: &mut Driver) -> (usize, usize) {
    let rows: Vec<usize> = d
        .hits()
        .iter()
        .filter_map(|(_, t)| match t {
            Target::Row { list: 0, i, .. } => Some(*i),
            _ => None,
        })
        .collect();
    (rows.iter().copied().min().unwrap_or(0), rows.len())
}

#[test]
fn a_drag_scrolls_a_list_with_the_pointer_and_opens_nothing() {
    let (mut d, log, at) = names();
    let row = |d: &mut Driver, n: usize| {
        d.hits()
            .iter()
            .find(|(_, t)| matches!(t, Target::Row { list: 0, i, .. } if *i == n))
            .map(|h| h.0)
            .expect("row on screen")
    };
    let r = row(&mut d, 2);
    let (x, y) = centre(r);
    d.press(x, y);
    assert_eq!(at.get(), 2);
    // Up three rows: the content follows, three rows on.
    d.move_to(x, y - 3).move_to(x, y - 3 * r.h - 2);
    assert_eq!(shown(&mut d).0, 3, "three rows on");
    assert!(at.get() >= 3, "the selection keeps in view: {}", at.get());
    d.release(x, y - 3 * r.h - 2);
    assert!(
        log.borrow().is_empty(),
        "a drag opens nothing: {:?}",
        log.borrow()
    );
    // And back down past the top: it stops at the first row.
    let (x, y) = centre(row(&mut d, 4));
    d.press(x, y).move_to(x, y + 10 * r.h);
    assert_eq!(shown(&mut d).0, 0);
    d.release(x, y + 10 * r.h);
    assert!(log.borrow().is_empty());
    assert!(d.lint().is_empty());
}

#[test]
fn a_press_that_moves_less_than_the_slop_still_clicks() {
    let (mut d, log, _) = names();
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 2, .. }));
    d.press(x, y).move_to(x + 4, y - 5).release(x + 4, y - 5);
    assert_eq!(*log.borrow(), ["open 2"]);
}

#[test]
fn a_finger_scrolls_a_list_as_the_mouse_does() {
    let (mut d, log, _) = names();
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 1, .. }));
    d.keys(&format!(
        "touch press {x} {y}\ntouch move {x} {}\ntouch release {x} {}",
        y - 60,
        y - 60
    ));
    assert!(shown(&mut d).0 >= 2, "{:?}", shown(&mut d));
    assert!(log.borrow().is_empty());
    // A tap still opens.
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { .. }));
    d.keys(&format!("touch click {x} {y}"));
    assert_eq!(log.borrow().len(), 1);
}

#[test]
fn a_spot_of_the_pages_own_keeps_its_drag() {
    let log = Log::default();
    let mut d = Driver::new(Canvas { log: log.clone() });
    let (x, y) = spot(&mut d, |t| t == Target::Raw(SWATCH));
    d.press(x, y)
        .move_to(x + 30, y + 20)
        .release(x + 30, y + 20);
    assert_eq!(
        *log.borrow(),
        [
            format!("swatch at {x},{y}"),
            format!("drag at {},{}", x + 30, y + 20),
        ],
        "no cancel, no scroll: the page's"
    );
}

struct Wall {
    grid: Grid,
    log: Log,
}

impl Page for Wall {
    fn title(&self) -> &str {
        "Wall"
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        if let Some(i) = self.grid.key(key) {
            self.log.borrow_mut().push(format!("open {i}"));
        }
    }

    fn draw(&self, ui: &mut Ui) {
        let tint = ui.theme().c.tints[0];
        let items: Vec<AppItem> = (0..40)
            .map(|_| AppItem {
                label: "A",
                note: "",
                visual: Visual::Letter { ch: 'A', tint },
                pinned: false,
                count: 0,
                tag: None,
            })
            .collect();
        ui.tiles(&self.grid, &items);
    }
}

#[test]
fn a_drag_scrolls_a_grid_a_row_of_tiles_at_a_time() {
    let log = Log::default();
    let mut d = Driver::new(Wall {
        grid: Grid::new(),
        log: log.clone(),
    });
    let first = |d: &mut Driver| {
        d.hits()
            .iter()
            .filter_map(|(_, t)| match t {
                Target::Cell { i, .. } => Some(*i),
                _ => None,
            })
            .min()
            .unwrap_or(0)
    };
    let cells: Vec<Rect> = d
        .hits()
        .iter()
        .filter(|(_, t)| matches!(t, Target::Cell { .. }))
        .map(|h| h.0)
        .collect();
    let cols = cells.iter().filter(|r| r.y == cells[0].y).count();
    let pitch = cells.iter().map(|r| r.y).find(|&y| y > cells[0].y).unwrap() - cells[0].y;
    let (x, y) = centre(cells[0]);
    d.press(x, y).move_to(x, y - 2 * pitch - 1);
    assert_eq!(first(&mut d), 2 * cols);
    d.release(x, y - 2 * pitch - 1);
    assert!(log.borrow().is_empty());
}

struct Shots {
    grid: gh0st_app::Tiles,
    log: Log,
}

const LEFT: u32 = 11;
const RIGHT: u32 = 12;
const UP: u32 = 13;
const DOWN: u32 = 14;

impl Page for Shots {
    fn title(&self) -> &str {
        "Shots"
    }

    fn commands(&self, c: &mut Commands) {
        c.arrows([LEFT, RIGHT, UP, DOWN], ["Left", "Right", "Up", "Down"]);
    }

    fn command(&mut self, id: u32, _: Step, _: &mut Cx) {
        let (dx, dy) = match id {
            LEFT => (-1, 0),
            RIGHT => (1, 0),
            UP => (0, -1),
            _ => (0, 1),
        };
        self.grid.step(dx, dy);
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        if key == Key::Enter {
            self.log
                .borrow_mut()
                .push(format!("open {}", self.grid.at()));
        }
    }

    fn draw(&self, ui: &mut Ui) {
        ui.pictures(&self.grid, |_| gh0st_app::media::Thumb::icon("image"));
    }
}

#[test]
fn a_drag_scrolls_a_grid_of_pictures_and_opens_nothing() {
    let log = Log::default();
    let mut grid = gh0st_app::Tiles::fitting(&gh0st_app::gfx::theme::CARDPUTER);
    grid.set_len(40);
    // The panel, as the grid is fitted to it.
    let page = Shots {
        grid,
        log: log.clone(),
    };
    let mut d = Driver::sized(page, 320, 170);
    let cells = |d: &mut Driver| -> Vec<(Rect, usize)> {
        d.hits()
            .iter()
            .filter_map(|(r, t)| match t {
                Target::Cell { i, .. } => Some((*r, *i)),
                _ => None,
            })
            .collect()
    };
    let shown = cells(&mut d);
    let cols = shown.iter().filter(|(r, _)| r.y == shown[0].0.y).count();
    let pitch = shown
        .iter()
        .map(|(r, _)| r.y)
        .find(|&y| y > shown[0].0.y)
        .unwrap()
        - shown[0].0.y;
    let (x, y) = centre(shown[1].0);
    d.press(x, y).move_to(x, y - 2 * pitch - 1);
    let first = cells(&mut d).iter().map(|c| c.1).min().unwrap();
    assert_eq!(first, 2 * cols, "two rows on");
    d.release(x, y - 2 * pitch - 1);
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    // Enter opens the selection, which the drag kept on screen.
    d.keys("enter");
    let at: usize = log.borrow()[0][5..].parse().unwrap();
    assert!(at >= 2 * cols, "on screen: {at}");
    assert!(d.lint().is_empty());
}

/// A first page that opens a second on Enter, and can say it has a step
/// of its own to go back.
struct Deep {
    inner: Rc<Cell<bool>>,
}

struct Leaf;

impl Page for Leaf {
    fn title(&self) -> &str {
        "Leaf"
    }

    fn draw(&self, ui: &mut Ui) {
        ui.text("A page over the first.");
    }
}

impl Page for Deep {
    fn title(&self) -> &str {
        "Deep"
    }

    fn icon(&self) -> &str {
        "folder"
    }

    fn can_back(&self) -> bool {
        self.inner.get()
    }

    fn back(&mut self, _: &mut Cx) -> bool {
        !self.inner.replace(false)
    }

    fn key(&mut self, key: Key, cx: &mut Cx) {
        if key == Key::Enter {
            cx.push(Leaf);
        }
    }

    fn draw(&self, ui: &mut Ui) {
        ui.text("The first page.");
    }
}

#[test]
fn the_bar_leads_with_back_past_the_first_page_and_a_press_on_it_is_esc() {
    // KEY_ESC is 1.
    let esc = |t: Target| t == Target::Key(1);
    let inner = Rc::new(Cell::new(false));
    let mut d = Driver::new(Deep {
        inner: inner.clone(),
    });
    assert!(
        !d.hits().iter().any(|(_, t)| esc(*t)),
        "the first page keeps its icon"
    );
    // A finger has no Esc: the arrow, or the title after it, goes back.
    d.keys("enter");
    assert_eq!(d.depth(), 2);
    let (x, y) = spot(&mut d, esc);
    assert!(y < d.frame().height() / 4, "it is in the top bar");
    d.click(x, y);
    assert_eq!(d.depth(), 1, "the arrow went back a page");
    // A first page with a step of its own shows it too.
    inner.set(true);
    d.keys("down");
    let (x, y) = spot(&mut d, esc);
    d.click(x, y);
    assert!(!inner.get(), "the page took its step back");
    assert_eq!(d.depth(), 1);
    assert!(
        !d.hits().iter().any(|(_, t)| esc(*t)),
        "and the icon is back"
    );
    // The menu over the first page: the arrow closes it, as Esc does.
    d.keys("8");
    assert!(d.menu_open());
    let (x, y) = spot(&mut d, esc);
    d.click(x, y);
    assert!(!d.menu_open());
    assert_eq!(d.depth(), 1);
}

/// A page over the first with no top bar: a picture, with its chips.
struct Picture;

impl Page for Picture {
    fn title(&self) -> &str {
        "Picture"
    }

    fn bars(&self) -> Bars {
        Bars::actions().over().chip(6, Chip::new("maximize", ""))
    }

    fn draw(&self, _: &mut Ui) {}
}

struct Album;

impl Page for Album {
    fn title(&self) -> &str {
        "Album"
    }

    fn bars(&self) -> Bars {
        Bars::actions().chip(6, Chip::new("maximize", ""))
    }

    fn key(&mut self, key: Key, cx: &mut Cx) {
        if key == Key::Enter {
            cx.push(Picture);
        }
    }

    fn draw(&self, _: &mut Ui) {}
}

#[test]
fn a_page_with_no_top_bar_shows_back_over_4() {
    let mut d = Driver::new(Album);
    assert!(
        !d.hits().iter().any(|(_, t)| *t == Target::Chip(4)),
        "the first page has nowhere to go back to"
    );
    d.keys("enter");
    assert_eq!(d.depth(), 2);
    let (x, y) = spot(&mut d, |t| t == Target::Chip(4));
    d.click(x, y);
    assert_eq!(d.depth(), 1, "4 is Back, and its chip says so");
}

#[test]
fn the_shell_hears_whether_its_bar_leads_with_back() {
    let mut d = Driver::new(Deep {
        inner: Rc::new(Cell::new(false)),
    });
    d.listen().shell_hello(&["5", "bar", "pointer"]);
    d.keys("down");
    let bars = |d: &mut Driver| -> Vec<String> {
        d.frame();
        d.heard()
            .into_iter()
            .filter(|l| l.starts_with("bar "))
            .collect()
    };
    let first = bars(&mut d);
    assert!(first.last().is_some_and(|b| b.ends_with(" 0")), "{first:?}");
    d.keys("enter");
    let deep = bars(&mut d);
    assert!(deep.last().is_some_and(|b| b.ends_with(" 1")), "{deep:?}");
    // The shell's click on its arrow comes as `pointer back`.
    d.shell_pointer(&["back", "10", "5"]);
    assert_eq!(d.depth(), 1);
}

/// Enter on a row asks before it wipes.
struct Wiper {
    list: List,
    log: Log,
}

impl Page for Wiper {
    fn title(&self) -> &str {
        "Wiper"
    }

    fn key(&mut self, key: Key, cx: &mut Cx) {
        if let Some(Action::Open(_)) = self.list.key(key) {
            cx.ask(1, Dialog::confirm("Wipe it?", "It can't be undone."));
        }
    }

    fn answer(&mut self, _: u32, a: Answer, _: &mut Cx) {
        self.log.borrow_mut().push(format!("{a:?}"));
    }

    fn draw(&self, ui: &mut Ui) {
        let rows: Vec<Row> = NAMES.iter().map(|n| Row::text(n)).collect();
        ui.list(&self.list, &rows);
    }
}

#[test]
fn a_click_queued_behind_the_one_that_opened_a_dialog_answers_nothing() {
    let log = Log::default();
    let mut d = Driver::new(Wiper {
        list: List::new(),
        log: log.clone(),
    });
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 0, .. }));
    let (x, y) = (x.to_string(), y.to_string());
    let press: &[&str] = &["press", &x, &y];
    let release: &[&str] = &["release", &x, &y];
    // A double click read in one wake: the second was aimed at the row,
    // on a frame from before the dialog. It must not be the dialog's Enter.
    d.shell_burst(&[press, release, press, release]);
    assert!(d.dialog().is_some(), "the dialog waits");
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    // Once it is drawn, a press off it cancels as before.
    d.click(2, 30);
    assert_eq!(*log.borrow(), ["No"]);
}

/// Folders as one page: Enter opens the selected one, whose rows are new.
struct Folders {
    list: List,
    depth: usize,
    log: Log,
    /// Opening pushes a page instead, which logs what it hears.
    push: bool,
}

/// A page that logs every pointer event it hears.
struct Heard {
    log: Log,
}

impl Page for Heard {
    fn title(&self) -> &str {
        "Leaf"
    }

    fn pointer(&mut self, e: &Pointer, _: &mut Cx) -> bool {
        self.log.borrow_mut().push(format!("leaf {:?}", e.kind));
        false
    }

    fn draw(&self, ui: &mut Ui) {
        ui.text("Leaf");
    }
}

impl Page for Folders {
    fn title(&self) -> &str {
        "Folders"
    }

    fn key(&mut self, key: Key, cx: &mut Cx) {
        if let Some(Action::Open(i)) = self.list.key(key) {
            self.log
                .borrow_mut()
                .push(format!("open {}/{i}", self.depth));
            if self.push {
                cx.push(Heard {
                    log: self.log.clone(),
                });
                return;
            }
            self.depth += 1;
            self.list.select(0);
        }
    }

    fn pointer(&mut self, e: &Pointer, _: &mut Cx) -> bool {
        if e.kind == PointerKind::Release {
            self.log.borrow_mut().push("release".into());
        }
        false
    }

    fn draw(&self, ui: &mut Ui) {
        let rows: Vec<Row> = NAMES.iter().map(|n| Row::text(n)).collect();
        ui.list(&self.list, &rows);
    }
}

fn folders(log: &Log) -> Driver {
    Driver::new(Folders {
        list: List::new(),
        depth: 0,
        log: log.clone(),
        push: false,
    })
}

/// What the burst words for a pointer event at row `i` are.
fn at_row(d: &mut Driver, i: usize) -> (String, String) {
    let (x, y) = spot(d, |t| matches!(t, Target::Row { i: j, .. } if j == i));
    (x.to_string(), y.to_string())
}

fn opens(log: &Log) -> Vec<String> {
    log.borrow()
        .iter()
        .filter(|l| l.starts_with("open"))
        .cloned()
        .collect()
}

#[test]
fn a_dropped_press_s_release_goes_nowhere_even_past_a_wheel() {
    let log = Log::default();
    let mut d = folders(&log);
    let (x, y) = at_row(&mut d, 2);
    d.shell_burst(&[
        &["press", &x, &y],
        &["release", &x, &y],
        &["press", &x, &y],
        &["wheel", &x, &y, "1"],
        &["release", &x, &y],
    ]);
    assert_eq!(*log.borrow(), ["release", "open 0/2"]);
}

#[test]
fn a_press_dropped_as_a_page_opened_has_its_release_dropped_in_a_later_wake() {
    let log = Log::default();
    let mut d = Driver::new(Folders {
        list: List::new(),
        depth: 0,
        log: log.clone(),
        push: true,
    });
    let (x, y) = at_row(&mut d, 2);
    d.shell_burst(&[&["press", &x, &y], &["release", &x, &y], &["press", &x, &y]]);
    // The new page is drawn, then the second click's release comes.
    d.shell_burst(&[&["release", &x, &y]]);
    assert_eq!(
        *log.borrow(),
        ["release", "open 0/2"],
        "the leaf heard nothing"
    );
}

#[test]
fn a_right_click_queued_behind_a_click_opens_no_menu_on_the_wrong_row() {
    let log = Log::default();
    let mut d = folders(&log);
    let (x, y) = at_row(&mut d, 2);
    d.shell_burst(&[&["press", &x, &y], &["release", &x, &y], &["menu", &x, &y]]);
    assert!(!d.menu_open());
    // On the new frame it opens as ever.
    d.keys(&format!("rclick {x} {y}"));
    assert!(d.menu_open());
}

#[test]
fn a_press_queued_behind_one_that_moved_the_selection_clicks_nothing() {
    let log = Log::default();
    let mut d = folders(&log);
    let (x1, y1) = at_row(&mut d, 1);
    let (x3, y3) = at_row(&mut d, 3);
    d.shell_burst(&[
        &["press", &x1, &y1],
        &["cancel", &x1, &y1],
        &["press", &x3, &y3],
        &["release", &x3, &y3],
    ]);
    assert!(opens(&log).is_empty(), "{:?}", log.borrow());
    // A click in one burst still opens what it is on.
    d.shell_burst(&[&["press", &x3, &y3], &["release", &x3, &y3]]);
    assert_eq!(opens(&log), ["open 0/3"]);
}

#[test]
fn a_wheel_under_a_held_press_takes_the_click_away() {
    let log = Log::default();
    let mut d = folders(&log);
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 1, .. }));
    d.press(x, y).wheel(x, y, 2).release(x, y);
    assert!(opens(&log).is_empty(), "{:?}", log.borrow());
}

#[test]
fn a_click_queued_behind_one_that_opened_a_folder_opens_nothing_more() {
    let log = Log::default();
    let mut d = folders(&log);
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 2, .. }));
    let (x, y) = (x.to_string(), y.to_string());
    let press: &[&str] = &["press", &x, &y];
    let release: &[&str] = &["release", &x, &y];
    // The second click of a double click, read in the wake of the first,
    // was aimed at the folder before: the new rows were never seen.
    d.shell_burst(&[press, release, press, release]);
    assert_eq!(opens(&log), ["open 0/2"]);
    // Clicks on the new frame work as ever.
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 1, .. }));
    d.click(x, y);
    assert_eq!(opens(&log), ["open 0/2", "open 1/1"]);
}

#[test]
fn wheel_notches_read_in_one_wake_stop_at_the_list_s_end() {
    let log = Log::default();
    let mut d = folders(&log);
    let (x, y) = spot(&mut d, |t| matches!(t, Target::Row { i: 0, .. }));
    let (x, y) = (x.to_string(), y.to_string());
    let notch: &[&str] = &["wheel", &x, &y, "4"];
    // Each burst was aimed at the frame where the first row was selected.
    d.shell_burst(&[notch, notch, notch]);
    d.keys("enter");
    assert_eq!(opens(&log), [format!("open 0/{}", NAMES.len() - 1)]);
}

#[test]
fn a_cover_that_comes_over_a_held_press_ends_it_for_the_page() {
    // A drag is held on the page's own spot and key 8 opens the menu. The
    // release lands on the menu, so the page would never hear it: a drag
    // timer of its own would run on under the cover.
    let log = Log::default();
    let mut d = Driver::new(Canvas { log: log.clone() });
    let (x, y) = spot(&mut d, |t| t == Target::Raw(SWATCH));
    d.press(x, y).move_to(x + 20, y);
    d.keys("8");
    assert!(d.menu_open());
    assert_eq!(
        log.borrow().last().map(String::as_str),
        Some(format!("cancel at {x},{y}").as_str()),
        "{:?}",
        log.borrow()
    );
    let heard = log.borrow().len();
    d.move_to(x + 30, y).release(x + 30, y);
    assert_eq!(log.borrow().len(), heard, "the rest is the cover's");
    assert!(d.menu_open(), "and the release clicks nothing on it");
}
