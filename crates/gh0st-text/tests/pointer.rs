//! A pointer in Text: a press puts the cursor on the character drawn
//! there, and the wheel scrolls with the cursor along.

use gh0st_app::Target;
use gh0st_app::testing::Driver;
use gh0st_text::app::{Editor, KeyModel, Options};
use std::path::{Path, PathBuf};

fn temp(name: &str, text: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gh0st-text-pointer-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

fn open(p: &Path, wrap: bool, size: Option<(i32, i32)>) -> Driver {
    let data = std::env::temp_dir().join(format!("gh0st-text-pdata-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    let opts = Options {
        keys: Some(KeyModel::Modeless),
        data: Some(data),
        wrap: Some(wrap),
        ..Options::default()
    };
    let page = Editor::open(Some(p), opts);
    let mut d = match size {
        Some((w, h)) => Driver::sized(page, w, h),
        None => Driver::new(page),
    };
    d.wait(100);
    d
}

/// The top left of the cursor's bar: a column of accent a cell tall.
fn caret(d: &mut Driver) -> (i32, i32) {
    let accent = gh0st_app::gfx::Theme::default().c.accent;
    let f = d.frame();
    for x in 0..f.width() {
        for y in 20..f.height() - 10 {
            if (0..10).all(|k| f.get(x, y + k) == accent) {
                return (x, y);
            }
        }
    }
    panic!("no cursor on screen");
}

/// The text's rect, as the frame marked it.
fn text_area(d: &mut Driver) -> gh0st_app::gfx::Rect {
    d.hits()
        .into_iter()
        .find(|(_, t)| matches!(t, Target::Raw(_)))
        .map(|(r, _)| r)
        .expect("the text is marked")
}

/// Types X where the cursor is and saves: what the file then holds.
fn mark(d: &mut Driver, p: &Path) -> Vec<u8> {
    d.keys("type X\nctrl+s");
    d.wait(100);
    std::fs::read(p).unwrap()
}

/// For each place the keys reach, a press on the cursor drawn there, from
/// the file's top, puts the cursor back there.
fn round_trip(name: &str, text: &[u8], wrap: bool, size: Option<(i32, i32)>, places: &[&str]) {
    for (i, keys) in places.iter().enumerate() {
        let want = {
            let p = temp(&format!("{name}-want-{i}.txt"), text);
            let mut d = open(&p, wrap, size);
            d.keys(keys);
            mark(&mut d, &p)
        };
        let p = temp(&format!("{name}-got-{i}.txt"), text);
        let mut d = open(&p, wrap, size);
        d.keys(keys);
        let (x, y) = caret(&mut d);
        d.keys("ctrl+up");
        d.click(x + 1, y + 2);
        assert!(d.lint().is_empty(), "{:?}", d.lint());
        let got = mark(&mut d, &p);
        assert_eq!(
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&want),
            "keys {keys:?}, wrap {wrap}"
        );
    }
}

const TEXT: &[u8] = "one\n\tx\u{65e5}\u{672c}y\nshort\nlast line\n".as_bytes();

#[test]
fn a_press_puts_the_cursor_on_the_character_drawn_there() {
    let places = [
        "fn+x\nfn+x",
        // Past the tab, on and after a wide character.
        "fn+x\nfn+c",
        "fn+x\nfn+c\nfn+c\nfn+c",
        "fn+x\nfn+c\nfn+c\nfn+c\nfn+c",
        "fn+x\nfn+x\nfn+x\nctrl+e",
    ];
    round_trip("plain", TEXT, false, None, &places);
    round_trip("wrap", TEXT, true, None, &places);
    round_trip("tall", TEXT, false, Some((320, 240)), &places);
}

#[test]
fn a_press_on_a_wrapped_line_s_second_row_lands_in_it() {
    let mut text = vec![b'a'; 70];
    text.extend_from_slice(b"bcdef\nend\n");
    let places = ["fn+x\nfn+up\nctrl+e\nfn+z\nfn+z"];
    round_trip("long", &text, true, None, &places);
}

#[test]
fn a_press_off_the_text_goes_to_the_nearest_place() {
    let p = temp("off.txt", TEXT);
    let mut d = open(&p, false, None);
    let a = text_area(&mut d);
    let (_, y) = caret(&mut d);
    let row = 12;
    // On the line numbers: the line's start.
    d.click(a.x + 1, y + row + 2);
    assert_eq!(
        mark(&mut d, &p),
        "one\nX\tx日本y\nshort\nlast line\n".as_bytes()
    );
    // Past a line's end: its end.
    d.click(a.right() - 8, y + 2 * row + 2);
    assert_eq!(
        mark(&mut d, &p),
        "one\nX\tx日本y\nshortX\nlast line\n".as_bytes()
    );
    // Under the last line: the end of the file.
    d.click(a.x + 40, a.bottom() - 2);
    assert_eq!(
        mark(&mut d, &p),
        "one\nX\tx日本y\nshortX\nlast line\nX".as_bytes()
    );
}

#[test]
fn the_wheel_scrolls_and_the_cursor_keeps_its_row() {
    let text: String = (1..=100).map(|i| format!("line {i}\n")).collect();
    for wrap in [false, true] {
        let p = temp(&format!("wheel-{wrap}.txt"), text.as_bytes());
        let mut d = open(&p, wrap, None);
        let a = text_area(&mut d);
        let (x, y) = caret(&mut d);
        d.wheel(a.x + 50, a.y + 30, 2);
        assert_eq!(caret(&mut d), (x, y), "the cursor stays on its row");
        let got = mark(&mut d, &p);
        assert!(
            got.starts_with(b"line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nXline 7\n"),
            "two notches, three rows each: {}",
            String::from_utf8_lossy(&got[..60])
        );
        d.wheel(a.x + 50, a.y + 30, -1);
        let got = mark(&mut d, &p);
        // The column it had, as Up keeps it.
        assert!(got.starts_with(b"line 1\nline 2\nline 3\nlXine 4\n"));
        // Up to the top, then the wheel moves nothing.
        d.wheel(a.x + 50, a.y + 30, -5);
        d.wheel(a.x + 50, a.y + 30, -5);
        assert_eq!(caret(&mut d).1, y);
        let got = mark(&mut d, &p);
        assert!(got.starts_with(b"liXne 1\n"));
        assert!(d.lint().is_empty());
    }
}

#[test]
fn a_press_in_hex_moves_the_cursor_and_types_nothing() {
    let mut bin = vec![0u8; 64];
    bin[10] = b'A';
    let p = temp("bin.dat", &bin);
    let mut d = open(&p, false, None);
    let a = text_area(&mut d);
    d.click(a.x + 100, a.y + 20).click(a.right() - 20, a.y + 5);
    assert!(d.lint().is_empty());
    d.keys("type X");
    assert_eq!(std::fs::read(&p).unwrap(), bin);
}

#[test]
fn the_find_bar_s_esc_takes_a_press() {
    let p = temp("find.txt", b"alpha\nbeta\n");
    let mut d = open(&p, false, None);
    d.keys("ctrl+f\ntype beta\nenter");
    let esc = d
        .hits()
        .into_iter()
        .find(|(_, t)| *t == Target::Key(gh0st_core::keys::code::ESC))
        .map(|(r, _)| r)
        .expect("the find bar marks Esc");
    d.click(esc.x + esc.w / 2, esc.y + esc.h / 2).wait(50);
    // Find is left: keys type into the text again, at the match.
    assert_eq!(mark(&mut d, &p), b"alpha\nXbeta\n");
}

#[test]
fn the_wheel_in_hex_stops_at_the_last_full_screen() {
    let bin: Vec<u8> = (0..4096u32).map(|i| (i % 7) as u8).collect();
    let p = temp("bigbin.dat", &bin);
    let mut d = open(&p, false, None);
    let a = text_area(&mut d);
    let before = pixels(&mut d);
    d.wheel(a.x + 50, a.y + 30, 2);
    assert_ne!(pixels(&mut d), before, "it scrolled");
    d.wheel(a.x + 50, a.y + 30, 500);
    let end = pixels(&mut d);
    // At the end the last row is on the foot: one more notch moves nothing.
    d.wheel(a.x + 50, a.y + 30, 1);
    assert_eq!(pixels(&mut d), end);
    // The screen is full: its last row has bytes on it.
    let bg = gh0st_app::gfx::Theme::default().c.bg;
    let f = d.frame();
    let cell = gh0st_app::gfx::cells::CellGrid::sized(0).ch;
    let foot = a.y + a.h / cell * cell;
    let ink = (foot - cell..foot)
        .flat_map(|y| (a.x..a.x + 100).map(move |x| (x, y)))
        .any(|(x, y)| f.get(x, y) != bg);
    assert!(ink, "the last row is drawn");
    assert!(d.lint().is_empty());
}

fn pixels(d: &mut Driver) -> Vec<u16> {
    let f = d.frame();
    (0..f.height())
        .flat_map(|y| (0..f.width()).map(move |x| (x, y)))
        .map(|(x, y)| f.get(x, y))
        .collect()
}

fn hundred(name: &str) -> (PathBuf, Driver) {
    let text: String = (1..=100).map(|i| format!("line {i}\n")).collect();
    let p = temp(name, text.as_bytes());
    let d = open(&p, false, None);
    (p, d)
}

/// A cell's height: a text row.
fn row_h() -> i32 {
    gh0st_app::gfx::cells::CellGrid::sized(0).ch
}

#[test]
fn a_mouse_drag_selects_from_the_press_to_the_pointer() {
    let (p, mut d) = hundred("select.txt");
    let (x, y) = caret(&mut d);
    let row = row_h();
    d.press(x + 1, y + 2)
        .move_to(x + 1, y + 2 + row)
        .move_to(x + 1, y + 2 + 2 * row)
        .release(x + 1, y + 2 + 2 * row);
    // Typing replaces what is selected: lines 1 and 2.
    let got = mark(&mut d, &p);
    assert!(
        got.starts_with(b"Xline 3\nline 4\n"),
        "{}",
        String::from_utf8_lossy(&got[..30])
    );
    assert!(d.lint().is_empty());
}

#[test]
fn a_mouse_held_past_the_foot_scrolls_and_selects_on_then_stops() {
    let (p, mut d) = hundred("edge.txt");
    let a = text_area(&mut d);
    let (x, y) = caret(&mut d);
    d.press(x + 1, y + 2)
        .move_to(x + 1, a.bottom() + 6)
        .wait(400);
    d.release(x + 1, a.bottom() + 6).wait(100);
    // Let go, nothing wakes: the edge's timer went with the press.
    assert_eq!(d.idle_wakes(3000), 0);
    let got = mark(&mut d, &p);
    let s = String::from_utf8_lossy(&got);
    let next = s.strip_prefix('X').expect(&s[..20]);
    let line: u32 = next[5..next.find('\n').unwrap()].parse().unwrap();
    let rows = (a.h / row_h()) as u32;
    assert!(
        line > rows + 5,
        "selected on past the screen: to line {line}"
    );
    // A pause mid-drag lets go too.
    let (_, mut d) = hundred("edge-pause.txt");
    d.press(x + 1, y + 2).move_to(x + 1, a.bottom() + 6);
    d.pause().wait(100);
    assert_eq!(d.idle_wakes(3000), 0);
}

#[test]
fn a_finger_drag_scrolls_and_a_tap_places_the_cursor() {
    let (p, mut d) = hundred("touch.txt");
    let (x, y) = caret(&mut d);
    let row = row_h();
    let up = y + 2 - 5 * row - 3;
    d.keys(&format!(
        "touch press {} {}\ntouch move {} {up}\ntouch release {} {up}",
        x + 20,
        y + 2,
        x + 20,
        x + 20
    ));
    // Five rows on, the cursor on its row and nothing selected.
    let got = mark(&mut d, &p);
    assert!(
        got.starts_with(b"line 1\nline 2\nline 3\nline 4\nline 5\nXline 6\n"),
        "{}",
        String::from_utf8_lossy(&got[..60])
    );
    let (p, mut d) = hundred("tap.txt");
    d.keys(&format!("touch click {} {}", x + 1, y + 2 + 2 * row));
    assert!(mark(&mut d, &p).starts_with(b"line 1\nline 2\nXline 3\n"));
}
