//! The notifications panel: every notice, newest first, opened from 5 in
//! the switcher or from home's menu. The cursor's notice grows to show
//! its body over more lines. Enter opens the notice's app, 8 or Del
//! clears one, 4 held clears them all (as in the switcher), Esc goes back.

use crate::hold::{HeldKey, HoldTick};
use crate::home::{self, Icon, Size};
use gh0st_core::notify::{self, Notice};
use gh0st_ui::Canvas;
use gh0st_ui::geom::Rect;
use gh0st_ui::text;
use gh0st_ui::theme::Theme;
use gh0st_ui::widgets::{self, Chip, Look, Message, Status};

/// A notice with the app it came from, as home shows that app.
#[derive(Clone)]
pub struct Row {
    pub notice: Notice,
    /// The app's name, or the poster's when no app answers to it.
    pub name: String,
    pub icon: Icon,
}

#[derive(Default)]
pub struct Panel {
    rows: Vec<Row>,
    selected: usize,
    top: usize,
    hold: HeldKey,
    /// Where the row under the pointer was when pressed: it may move as it
    /// grows.
    pressed: Option<Rect>,
}

impl Panel {
    /// New rows, keeping the cursor on the same notice.
    pub fn set(&mut self, rows: Vec<Row>) {
        let keep = self.selected().map(|r| r.notice.id());
        self.rows = rows;
        self.selected = keep
            .and_then(|id| self.rows.iter().position(|r| r.notice.id() == id))
            .unwrap_or(0)
            .min(self.rows.len().saturating_sub(1));
        if self.rows.is_empty() {
            self.hold.cancel();
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn selected(&self) -> Option<&Row> {
        self.rows.get(self.selected)
    }

    /// Back to the newest, as the panel opens.
    pub fn reset(&mut self) {
        self.selected = 0;
        self.top = 0;
        self.hold.cancel();
    }

    pub fn move_by(&mut self, d: i32) {
        self.hold.cancel();
        let n = self.rows.len() as i32;
        if n == 0 {
            return;
        }
        self.selected = (self.selected as i32 + d).clamp(0, n - 1) as usize;
    }

    /// The notice whose row is under `(x, y)`, as the last frame drew it.
    pub fn row_at(&self, t: &Theme, x: i32, y: i32) -> Option<usize> {
        self.rects(t)
            .find(|(_, r)| r.contains(x, y))
            .map(|(i, _)| i)
    }

    /// Whether a release at `(x, y)` is still on the row that was pressed.
    pub fn on_pressed(&self, x: i32, y: i32) -> bool {
        self.pressed.is_some_and(|r| r.contains(x, y))
    }

    /// The rows on screen and where each sits.
    fn rects<'a>(&'a self, t: &'a Theme) -> impl Iterator<Item = (usize, Rect)> + 'a {
        let b = widgets::body(t);
        let list = self.list(t);
        let mut y = list.y;
        (self.top..self.rows.len()).map_while(move |i| {
            let h = self.height(t, i);
            let r = Rect::new(t.m.margin, y, b.w - 2 * t.m.margin, h);
            y += h;
            (y <= list.bottom()).then_some((i, r))
        })
    }

    /// The part of the body that rows fill: whole collapsed rows, centred,
    /// or all of it while one is grown, so a neighbour stays in view.
    fn list(&self, t: &Theme) -> Rect {
        let b = widgets::body(t);
        if self.lines(t, self.selected).len() > 1 {
            return b;
        }
        let h = Self::rows_on_screen(t) as i32 * row_h(t);
        Rect::new(0, b.y + (b.h - h) / 2, b.w, h)
    }

    /// The body's lines on row `i`: one, or for the cursor's notice as many
    /// as it needs and the list holds.
    fn lines(&self, t: &Theme, i: usize) -> Vec<String> {
        let Some(row) = self.rows.get(i) else {
            return Vec::new();
        };
        let body = if row.notice.body.is_empty() {
            row.name.as_str()
        } else {
            row.notice.body.as_str()
        };
        if i != self.selected {
            return vec![body.to_string()];
        }
        let max = 1 + (widgets::body(t).h - row_h(t)) / LINE_H;
        let w = widgets::body(t).w - 2 * t.m.margin - text_x(t) - 8;
        text::wrap_max(t.f.small, body, w, max.max(1) as usize)
    }

    fn height(&self, t: &Theme, i: usize) -> i32 {
        let more = if i == self.selected {
            self.lines(t, i).len().saturating_sub(1) as i32
        } else {
            0
        };
        row_h(t) + more * LINE_H
    }

    /// Whether rows `from..=to` all fit on screen.
    fn fits(&self, t: &Theme, from: usize, to: usize) -> bool {
        (from..=to).map(|i| self.height(t, i)).sum::<i32>() <= self.list(t).h
    }

    /// Scrolls so the cursor's row is whole, with no room left under the
    /// last row while there are rows above.
    fn follow(&mut self, t: &Theme) {
        let Some(last) = self.rows.len().checked_sub(1) else {
            self.top = 0;
            return;
        };
        self.top = self.top.min(self.selected);
        while self.top < self.selected && !self.fits(t, self.top, self.selected) {
            self.top += 1;
        }
        while self.top > 0 && self.fits(t, self.top - 1, last) {
            self.top -= 1;
        }
    }

    /// The cursor's notice, counted from the newest.
    pub fn index(&self) -> usize {
        self.selected
    }

    /// A press on row `i`: keeps where it was, for [`Panel::on_pressed`].
    /// Call it before [`Panel::select`] grows the row.
    pub fn press(&mut self, t: &Theme, i: usize) {
        let found = self.rects(t).find(|&(j, _)| j == i).map(|(_, r)| r);
        self.pressed = found;
    }

    /// Puts the cursor on notice `i`, as a click does.
    pub fn select(&mut self, i: usize) {
        self.hold.cancel();
        self.selected = i.min(self.rows.len().saturating_sub(1));
    }

    /// The first notice on screen.
    pub fn top(&self) -> usize {
        self.top
    }

    /// How far a drag goes for one notice.
    pub fn pitch(t: &Theme) -> i32 {
        row_h(t)
    }

    /// A drag moved the list `steps` notices on from `top0`: the cursor
    /// stays on one on screen. True when anything moved.
    pub fn scroll_to(&mut self, t: &Theme, top0: usize, steps: i32) -> bool {
        let n = self.rows.len();
        if n == 0 {
            return false;
        }
        let (top, sel) = (self.top, self.selected);
        let per = Self::rows_on_screen(t);
        let last = n.saturating_sub(per) as i64;
        self.top = (top0 as i64 + steps as i64).clamp(0, last) as usize;
        self.selected = sel.clamp(self.top, (self.top + per - 1).min(n - 1));
        // Grown, it may not fit this far down.
        if !self.fits(t, self.top, self.selected) {
            self.selected = self.top;
        }
        self.hold.cancel();
        (self.top, self.selected) != (top, sel)
    }

    /// Starts the hold that clears every notice, while key `code` is down.
    pub fn hold_all(&mut self, code: u16, now: u64) {
        if !self.rows.is_empty() {
            self.hold.start(code, now);
        }
    }

    pub fn holding(&self) -> bool {
        self.hold.holding()
    }

    pub fn cancel_hold(&mut self) {
        self.hold.cancel();
    }

    pub fn let_go(&mut self, code: u16) -> bool {
        self.hold.let_go(code)
    }

    pub fn hold_at(&self) -> Option<u64> {
        self.hold.at()
    }

    pub fn hold_tick(&mut self, now: u64) -> HoldTick {
        self.hold.tick(now)
    }

    fn rows_on_screen(t: &Theme) -> usize {
        (widgets::body(t).h / row_h(t)).max(1) as usize
    }

    pub fn draw(&mut self, c: &mut Canvas, t: &Theme, status: &Status, now_secs: u64) {
        c.clear(widgets::body(t), t.c.bg);
        widgets::status_bar(c, t, status);
        let none = Chip::default();
        if self.rows.is_empty() {
            let m = Message {
                icon: "bell",
                tone: None,
                text: "No notifications",
                note: "Apps and updates leave them here",
                keys: &[],
            };
            widgets::message(c, t, widgets::body(t), &m);
            widgets::action_bar(c, t, &[none; 5]);
            return;
        }
        self.follow(t);
        let shown: Vec<_> = self.rects(t).collect();
        for &(i, r) in &shown {
            let lines = self.lines(t, i);
            draw_row(c, t, r, &self.rows[i], &lines, now_secs, i == self.selected);
        }
        let list = self.list(t);
        let track = Rect::new(t.m.margin, list.y, list.w - 2 * t.m.margin, list.h);
        widgets::scrollbar(c, t, track, self.top, shown.len(), self.rows.len());
        let all = Chip {
            icon: "copy-x",
            word: "All",
            look: match self.hold.fill() {
                Some(pc) => Look::Hold(pc),
                None => Look::Danger,
            },
        };
        let clear = Chip {
            icon: "check",
            word: "Clear",
            look: Look::Normal,
        };
        let mut bar = [all, none, none, none, clear];
        if let Some(row) = self.selected() {
            for (k, id) in action_keys(&row.notice).iter().enumerate() {
                if let Some(label) = id.and_then(|id| row.notice.action(id)) {
                    bar[k + 1] = Chip {
                        icon: "",
                        word: label,
                        look: Look::Normal,
                    };
                }
            }
        }
        widgets::action_bar(c, t, &bar);
    }
}

/// The action on keys 5, 6 and 7: one sits on 6, two on 5 and 7.
pub fn action_keys(n: &Notice) -> [Option<&str>; 3] {
    let ids: Vec<&str> = n.actions.iter().map(|(i, _)| i.as_str()).collect();
    match ids.as_slice() {
        [] => [None; 3],
        [a] => [None, Some(a), None],
        [a, b] => [Some(a), None, Some(b)],
        [a, b, c, ..] => [Some(a), Some(b), Some(c)],
    }
}

fn row_h(t: &Theme) -> i32 {
    t.m.app_row_h
}

/// Between the lines of a grown body.
const LINE_H: i32 = 13;

/// Where a row's title and body start, from the row's left.
fn text_x(t: &Theme) -> i32 {
    6 + t.m.badge_small + 10
}

/// The app's badge, the title, the body under it, the age on the right.
fn draw_row(
    c: &mut Canvas,
    t: &Theme,
    r: Rect,
    row: &Row,
    body: &[String],
    now_secs: u64,
    selected: bool,
) {
    if selected {
        widgets::selection(c, t, r);
    }
    let b = t.m.badge_small;
    let br = Rect::new(r.x + 6, r.y + (row_h(t) - b) / 2, b, b);
    let v = home::visual(t, &row.icon, &row.name, Size::Small);
    widgets::badge(c, t, br, &v, selected);
    let age = notify::age(row.notice.time, now_secs);
    let line = Rect::new(r.x, r.y + 2, r.w - 8, 16);
    let right = widgets::text_right(c, t.f.small, r.right() - 8, line, &age, t.c.muted) - 8;
    let x = r.x + text_x(t);
    let title = if selected { t.f.body_bold } else { t.f.body };
    let col = if selected { t.c.fg } else { widgets::soft(t) };
    title.draw_elided(c, x, r.y + 15, &row.notice.title, right - x, col);
    for (n, line) in body.iter().enumerate() {
        let y = r.y + 29 + n as i32 * LINE_H;
        t.f.small
            .draw_elided(c, x, y, line, r.right() - 8 - x, t.c.muted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(tag: &str) -> Row {
        Row {
            notice: Notice {
                app: "a".into(),
                tag: tag.into(),
                title: tag.into(),
                ..Notice::default()
            },
            name: "A".into(),
            icon: Icon::Letter { tint: 0 },
        }
    }

    #[test]
    fn new_rows_keep_the_cursor_on_its_notice() {
        let mut p = Panel::default();
        p.set(vec![row("x"), row("y"), row("z")]);
        p.move_by(2);
        p.set(vec![row("new"), row("x"), row("y"), row("z")]);
        assert_eq!(p.selected().unwrap().notice.tag, "z");
        p.set(vec![row("x")]);
        assert_eq!(p.selected().unwrap().notice.tag, "x");
        p.set(Vec::new());
        assert!(p.selected().is_none());
    }

    #[test]
    fn a_point_finds_its_row_and_none_past_the_last() {
        let t = Theme::default();
        let mut p = Panel::default();
        p.set(vec![row("x"), row("y")]);
        let b = widgets::body(&t);
        let per = Panel::rows_on_screen(&t) as i32;
        let y0 = b.y + (b.h - per * row_h(&t)) / 2;
        assert_eq!(p.row_at(&t, 100, y0 + 2), Some(0));
        assert_eq!(p.row_at(&t, 100, y0 + row_h(&t) + 2), Some(1));
        assert_eq!(p.row_at(&t, 100, y0 + 2 * row_h(&t) + 2), None);
        assert_eq!(p.row_at(&t, 100, t.m.bar_h - 1), None, "not the bar");
        p.select(1);
        assert_eq!(p.selected().unwrap().notice.tag, "y");
    }

    const LONG: &str = "nmap is not installed in the Kali rootfs yet. Open the \
        Terminal and run gh0st kali install, then start the scan again.";

    fn long(tag: &str) -> Row {
        let mut r = row(tag);
        r.notice.body = LONG.into();
        r
    }

    #[test]
    fn the_cursors_notice_grows_to_its_whole_body() {
        let t = Theme::default();
        let mut p = Panel::default();
        p.set(vec![long("x"), long("y")]);
        assert!(p.lines(&t, 0).len() > 1);
        assert_eq!(p.lines(&t, 0).join(" "), LONG);
        assert_eq!(p.lines(&t, 1).len(), 1, "the others stay one line");
        assert!(p.height(&t, 0) > row_h(&t));
        assert_eq!(p.height(&t, 1), row_h(&t));
    }

    #[test]
    fn a_grown_notice_is_always_whole_on_screen() {
        let t = Theme::default();
        let mut p = Panel::default();
        let mut huge = long("huge");
        huge.notice.body = LONG.repeat(10);
        p.set(vec![row("a"), row("b"), row("c"), huge, row("e")]);
        for d in [1, 1, 1, 1, -1, -1, -1, -1] {
            p.move_by(d);
            p.follow(&t);
            assert!(p.rects(&t).any(|(i, _)| i == p.index()), "{}", p.index());
        }
    }

    #[test]
    fn a_click_holds_though_the_row_moves_as_it_grows() {
        let t = Theme::default();
        let mut p = Panel::default();
        p.set(vec![long("x"), row("y"), row("z")]);
        let (_, r) = p.rects(&t).nth(1).unwrap();
        p.press(&t, 1);
        p.select(1);
        assert_ne!(p.rects(&t).nth(1).unwrap().1.y, r.y);
        assert!(p.on_pressed(r.x + 1, r.y + 1));
        assert!(!p.on_pressed(r.x + 1, r.bottom() + 1));
    }

    #[test]
    fn nothing_to_clear_nothing_to_hold() {
        let mut p = Panel::default();
        p.hold_all(5, 0);
        assert!(!p.holding());
        p.set(vec![row("x")]);
        p.hold_all(5, 0);
        assert!(p.holding());
        p.move_by(1);
        assert!(!p.holding());
    }
}
