//! A widget of an app's own, built only from the SDK's public parts: it
//! takes its place in the flow, draws in the theme's roles, marks its spots
//! for a pointer and hears keys, and two of it share a page.

use gh0st_app::gfx::Rect;
use gh0st_app::prelude::*;
use gh0st_app::testing::Driver;
use std::cell::Cell;
use std::rc::Rc;

/// A number with a minus and a plus: Left and Right step it, and so does a
/// press on either sign.
struct Stepper {
    value: i32,
    max: i32,
}

impl Stepper {
    /// Its spots: `id` is the minus, `id + 1` the plus.
    fn draw(&self, ui: &mut Ui, id: u32, label: &str, focused: bool) {
        let h = ui.theme().m.row_h;
        let r = ui.take(h);
        let (x, w) = ui.column();
        let t = *ui.theme();
        let r = Rect::new(x, r.y, w, r.h);
        if focused {
            ui.canvas().round_rect(r, t.m.radius, t.c.surface);
        }
        let base = r.y + (r.h + t.f.body.cap()) / 2;
        t.f.body.draw(ui.canvas(), r.x + 8, base, label, t.c.fg);
        let sign = |ui: &mut Ui, at: i32, s: &str, spot: u32| {
            let b = Rect::new(at, r.y + 2, r.h - 4, r.h - 4);
            ui.canvas().round_rect(b, t.m.radius, t.c.border);
            let sw = t.f.body_bold.measure(s);
            t.f.body_bold
                .draw(ui.canvas(), b.x + (b.w - sw) / 2, base, s, t.c.fg);
            ui.hit(b, Target::Raw(spot));
        };
        let right = r.right() - 8;
        sign(ui, right - (r.h - 4), "+", id + 1);
        let n = self.value.to_string();
        let nw = t.f.body.measure(&n);
        let nx = right - (r.h - 4) - 8 - nw;
        t.f.body.draw(ui.canvas(), nx, base, &n, t.c.accent);
        sign(ui, nx - 8 - (r.h - 4), "\u{2212}", id);
    }

    fn step(&mut self, by: i32) -> bool {
        let v = (self.value + by).clamp(0, self.max);
        let moved = v != self.value;
        self.value = v;
        moved
    }

    fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Left => self.step(-1),
            Key::Right => self.step(1),
            _ => false,
        }
    }

    fn pointer(&mut self, e: &Pointer, id: u32) -> bool {
        // A press on a sign is taken, at the ends too: it is no list row.
        let by = match (e.kind, e.target) {
            (PointerKind::Press, Some(Target::Raw(s))) if s == id => -1,
            (PointerKind::Press, Some(Target::Raw(s))) if s == id + 1 => 1,
            _ => return false,
        };
        self.step(by);
        true
    }
}

const COPIES: u32 = 10;
const SIZE: u32 = 20;

struct Print {
    copies: Stepper,
    size: Stepper,
    on_size: bool,
    /// The two values, for the test to read.
    out: Rc<Cell<(i32, i32)>>,
}

impl Print {
    fn tell(&self) {
        self.out.set((self.copies.value, self.size.value));
    }
}

impl Page for Print {
    fn title(&self) -> &str {
        "Print"
    }

    fn key(&mut self, key: Key, _: &mut Cx) {
        match key {
            Key::Up | Key::Down => self.on_size = !self.on_size,
            k if self.on_size => {
                self.size.key(k);
            }
            k => {
                self.copies.key(k);
            }
        }
        self.tell();
    }

    fn pointer(&mut self, e: &Pointer, _: &mut Cx) -> bool {
        let took = self.copies.pointer(e, COPIES) || self.size.pointer(e, SIZE);
        self.tell();
        took
    }

    fn draw(&self, ui: &mut Ui) {
        ui.heading("Print");
        self.copies.draw(ui, COPIES, "Copies", !self.on_size);
        self.size.draw(ui, SIZE, "Size", self.on_size);
        // A built-in part goes on under it, in the same flow.
        ui.note("Left and Right change it.");
    }
}

fn page(out: &Rc<Cell<(i32, i32)>>) -> Print {
    Print {
        copies: Stepper { value: 1, max: 9 },
        size: Stepper { value: 3, max: 5 },
        on_size: false,
        out: out.clone(),
    }
}

fn spot(d: &mut Driver, id: u32) -> (i32, i32) {
    let r = d
        .hits()
        .iter()
        .find(|(_, t)| *t == Target::Raw(id))
        .map(|h| h.0)
        .expect("the spot is marked");
    (r.x + r.w / 2, r.y + r.h / 2)
}

fn check(w: i32, h: i32) {
    let out = Rc::new(Cell::new((0, 0)));
    let mut d = Driver::sized(page(&out), w, h);
    assert!(d.lint().is_empty(), "{:?}", d.lint());
    // Keys step the one in focus; at its end it stops.
    d.keys("right\nright\nleft");
    assert_eq!(out.get(), (2, 3));
    d.keys("down\nright\nright\nright\nright");
    assert_eq!(out.get(), (2, 5));
    // The pointer steps either, wherever its signs are.
    let (x, y) = spot(&mut d, COPIES + 1);
    d.click(x, y).click(x, y);
    let (x, y) = spot(&mut d, SIZE);
    d.click(x, y);
    assert_eq!(out.get(), (4, 4));
    assert!(d.lint().is_empty(), "{:?}", d.lint());
    let (cx, cy) = spot(&mut d, COPIES);
    let (sx, sy) = spot(&mut d, SIZE + 1);
    assert!(
        cy < sy && cx < sx,
        "each in its own row, signs on the right"
    );
    // The marks stay in the page, under the top bar.
    let m = gh0st_app::gfx::Theme::sized(
        gh0st_app::gfx::theme::PALETTES[0],
        d.frame().bounds().w,
        d.frame().bounds().h,
    )
    .m;
    for (r, _) in d.hits() {
        assert!(r.y >= m.bar_h && r.right() <= m.width, "{r:?}");
    }
}

#[test]
fn an_app_s_own_widget_draws_takes_keys_and_a_pointer() {
    check(320, 170);
    check(320, 240);
    check(480, 270);
}
