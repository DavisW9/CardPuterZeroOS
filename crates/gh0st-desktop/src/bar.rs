//! The top bar on the TV and its app menu: what each shows, where each
//! part sits, and their pictures, drawn with gh0st-ui at TV size. Pure:
//! `real.rs` shows the pictures in layer-shell surfaces and turns the
//! parts clicked into actions.
//!
//! The bar, left to right: Apps, a button for each window (the focused one
//! marked, a close mark under the pointer), an app still opening, then the
//! focused window's float, fullscreen and close, then Bluetooth, the
//! network, the battery and the clock. With no window it says how to open
//! the menu from the keyboard.
//!
//! The menu is the keyboard's way to everything the bar does: type to
//! find an app, the arrows and Enter to open it, and a Windows column to
//! switch windows and float, fill or close the focused one.

use crate::tree::ConId;
use crate::tv::WindowId;
use gh0st_core::status::Net;
use gh0st_ui::canvas::Canvas;
use gh0st_ui::color::Color;
use gh0st_ui::font::Font;
use gh0st_ui::geom::Rect;
use gh0st_ui::icon::{self, IconSize};
use gh0st_ui::image::Image;
use gh0st_ui::theme::{TV, Theme};
use gh0st_ui::widgets::{self, LOGO};
use std::rc::Rc;

const TEXT: Font = TV.text;
const TEXT_BOLD: Font = TV.text_bold;
const ICON: IconSize = IconSize::Bar;
/// Between status items.
const STATUS_GAP: i32 = 14;
const BATTERY_W: i32 = 22;
const BATTERY_H: i32 = 11;
/// The keys that open the menu, as the bar's hint names them.
pub const MENU_KEYS: &str = "Alt+Space";

/// A window as the bar knows it: by sway's container id while the IPC is
/// up, by its Wayland handle when it isn't. The two never mix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Win {
    Con(ConId),
    Handle(WindowId),
}

/// A window, as its button shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: Win,
    pub title: String,
    pub app_id: String,
    pub focused: bool,
    pub fullscreen: bool,
    pub floating: bool,
    pub urgent: bool,
}

/// The device's state, as its own top bar has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub clock: String,
    /// Percent, and charging.
    pub battery: Option<(u8, bool)>,
    pub net: Net,
    pub bluetooth: bool,
}

impl Default for Status {
    fn default() -> Status {
        Status {
            clock: String::new(),
            battery: None,
            net: Net::None,
            bluetooth: false,
        }
    }
}

/// What a click on the bar lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Apps,
    Task(Win),
    /// The close mark on a window's button.
    CloseTask(Win),
    /// The focused window's controls.
    Float,
    Fullscreen,
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub width: i32,
    pub tasks: Vec<Task>,
    /// Apps asked to open whose window hasn't come yet.
    pub opening: Vec<String>,
    pub status: Status,
    /// Under the pointer.
    pub hover: Option<Part>,
    pub menu_open: bool,
}

/// A button's box on the bar: the bar's height less a margin above and
/// below.
fn button(x: i32, w: i32) -> Rect {
    let m = (TV.bar_h - TV.bar_h * 3 / 4) / 2;
    Rect::new(x, m, w, TV.bar_h - 2 * m)
}

fn apps_w() -> i32 {
    TV.pad + TV.icon + TV.pad / 2 + TEXT_BOLD.measure("Apps") + TV.pad
}

/// An icon-only button.
fn icon_w() -> i32 {
    TV.icon + 2 * TV.pad
}

/// A key's name in a pill, as the device draws keys: its width.
fn pill_w(key: &str) -> i32 {
    TEXT.measure(key) + 2 * TV.pad
}

/// Draws a key pill whose left edge is `x`, centred in `r`'s height.
/// Returns its right edge.
fn pill(c: &mut Canvas, t: &Theme, x: i32, r: Rect, key: &str) -> i32 {
    let w = pill_w(key);
    let h = TV.bar_h * 5 / 8;
    let pr = Rect::new(x, r.y + (r.h - h) / 2, w, h);
    c.stroke_round_rect(pr, TV.radius / 2, t.c.border);
    widgets::text_in(
        c,
        TEXT,
        Rect::new(x + TV.pad, pr.y, w - 2 * TV.pad, h),
        key,
        t.c.fg,
    );
    x + w
}

impl Bar {
    pub fn new(width: i32) -> Bar {
        Bar {
            width,
            tasks: Vec::new(),
            opening: Vec::new(),
            status: Status::default(),
            hover: None,
            menu_open: false,
        }
    }

    fn focused(&self) -> Option<&Task> {
        self.tasks.iter().find(|t| t.focused)
    }

    fn status_w(&self) -> i32 {
        let s = &self.status;
        let mut w = TEXT_BOLD.measure(&s.clock);
        if let Some((p, _)) = s.battery {
            w += STATUS_GAP + BATTERY_W + 2 + 4 + TEXT.measure(&format!("{p}%"));
        }
        w += STATUS_GAP + TV.icon;
        if s.bluetooth {
            w += STATUS_GAP + TV.icon;
        }
        w
    }

    /// Where windows' buttons go: after Apps, before the controls.
    fn task_area(&self) -> (i32, i32) {
        let mut right = self.width - TV.pad - self.status_w() - 2 * STATUS_GAP;
        if self.focused().is_some() {
            right -= 3 * icon_w() + 3 * (TV.gap / 2) + TV.gap * 2;
        }
        (TV.gap + apps_w() + TV.gap * 3, right)
    }

    /// The width each window's button takes, and how many fit.
    fn task_slots(&self) -> (i32, usize) {
        let (left, right) = self.task_area();
        let room = (right - left).max(0);
        let n = (self.tasks.len() + self.opening.len()) as i32;
        if n == 0 {
            return (0, 0);
        }
        let w = (room / n - TV.gap).clamp(TV.task_min, TV.task_w);
        (w, ((room + TV.gap) / (w + TV.gap)).max(0) as usize)
    }

    /// Every part's box, the close marks before the buttons they sit on.
    pub fn parts(&self) -> Vec<(Rect, Part)> {
        let mut out = vec![(button(TV.gap, apps_w()), Part::Apps)];
        if self.focused().is_some() {
            let mut right = self.width - TV.pad - self.status_w() - 2 * STATUS_GAP;
            for p in [Part::Close, Part::Fullscreen, Part::Float] {
                right -= icon_w();
                out.push((button(right, icon_w()), p));
                right -= TV.gap / 2;
            }
        }
        let (w, fit) = self.task_slots();
        let mut x = self.task_area().0;
        for t in self.tasks.iter().take(fit) {
            let r = button(x, w);
            let c = r.h;
            out.push((Rect::new(r.right() - c, r.y, c, r.h), Part::CloseTask(t.id)));
            out.push((r, Part::Task(t.id)));
            x += w + TV.gap;
        }
        out
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Part> {
        self.parts()
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, p)| p)
    }

    pub fn draw(&self, c: &mut Canvas, t: &Theme) {
        let full = Rect::new(0, 0, self.width, TV.bar_h);
        c.clear(full, t.c.bg);
        c.hline(0, self.width, TV.bar_h - 1, t.c.border);
        let parts = self.parts();
        let hovered = |p: Part| self.hover == Some(p);
        let mut shown = 0;
        for (r, part) in &parts {
            match *part {
                Part::Apps => self.draw_apps(c, t, *r),
                Part::Task(id) => {
                    let Some(task) = self.tasks.iter().find(|x| x.id == id) else {
                        continue;
                    };
                    let close = hovered(Part::CloseTask(id));
                    draw_task(c, t, *r, task, hovered(*part) || close, close);
                    shown += 1;
                }
                Part::CloseTask(_) => {}
                Part::Float => icon_button(c, t, *r, "copy", hovered(*part), t.c.fg),
                Part::Fullscreen => {
                    let full = self.focused().is_some_and(|f| f.fullscreen);
                    let name = if full { "minimize" } else { "maximize" };
                    icon_button(c, t, *r, name, hovered(*part), t.c.fg);
                }
                Part::Close => icon_button(c, t, *r, "x", hovered(*part), t.c.critical),
            }
        }
        let (w, fit) = self.task_slots();
        let (left, _) = self.task_area();
        for (i, label) in self.opening.iter().enumerate() {
            let slot = shown + i;
            if slot >= fit {
                break;
            }
            let r = button(left + slot as i32 * (w + TV.gap), w);
            draw_opening(c, t, r, label);
        }
        if self.tasks.is_empty() && self.opening.is_empty() {
            self.draw_hint(c, t, left);
        }
        self.draw_status(c, t);
    }

    /// With no window: how to open the menu from the keyboard.
    fn draw_hint(&self, c: &mut Canvas, t: &Theme, x: i32) {
        let r = Rect::new(0, 0, self.width, TV.bar_h - 1);
        let x = pill(c, t, x, r, MENU_KEYS) + TV.pad;
        let tr = Rect::new(x, r.y, TEXT.measure("opens the apps"), r.h);
        widgets::text_in(c, TEXT, tr, "opens the apps", t.c.muted);
    }

    fn draw_apps(&self, c: &mut Canvas, t: &Theme, r: Rect) {
        let (fill, ink, mark) = if self.menu_open {
            (Some(t.c.accent), t.c.accent_fg, t.c.accent_fg)
        } else if self.hover == Some(Part::Apps) {
            (Some(t.c.surface), t.c.fg, t.c.accent)
        } else {
            (None, t.c.fg, t.c.accent)
        };
        if let Some(f) = fill {
            c.round_rect(r, TV.radius, f);
        }
        let (_, iy) = r.centre(TV.icon, TV.icon);
        icon::draw(c, LOGO, ICON, r.x + TV.pad, iy, mark);
        let tx = r.x + TV.pad + TV.icon + TV.pad / 2;
        let tr = Rect::new(tx, r.y, r.right() - tx - TV.pad, r.h);
        widgets::text_in(c, TEXT_BOLD, tr, "Apps", ink);
    }

    fn draw_status(&self, c: &mut Canvas, t: &Theme) {
        let s = &self.status;
        let r = Rect::new(0, 0, self.width, TV.bar_h - 1);
        let mut x = widgets::text_right(c, TEXT_BOLD, self.width - TV.pad, r, &s.clock, t.c.fg);
        if let Some((p, charging)) = s.battery {
            x = battery(c, t, x - STATUS_GAP, r, p, charging);
        }
        x -= STATUS_GAP + TV.icon;
        let iy = (r.h - TV.icon) / 2;
        match s.net {
            Net::Wifi(level) => {
                widgets::signal_bars(c, x + 2, iy + 2, 12, level, t.c.fg, t.c.border);
            }
            Net::Ethernet => {
                icon::draw(c, "ethernet-port", ICON, x, iy, t.c.fg);
            }
            Net::Hotspot => {
                icon::draw(c, "radio-tower", ICON, x, iy, t.c.fg);
            }
            Net::None => {
                icon::draw(c, "wifi-off", ICON, x, iy, t.c.muted);
            }
        }
        if s.bluetooth {
            x -= STATUS_GAP + TV.icon;
            icon::draw(c, "bluetooth", ICON, x, iy, t.c.fg);
        }
    }
}

fn draw_task(c: &mut Canvas, t: &Theme, r: Rect, task: &Task, hover: bool, on_close: bool) {
    if task.focused || hover {
        c.round_rect(r, TV.radius, t.c.surface);
    }
    if task.focused {
        let m = Rect::new(
            r.x + TV.radius,
            r.bottom() - TV.mark_h,
            r.w - 2 * TV.radius,
            TV.mark_h,
        );
        c.fill(m, t.c.accent);
    }
    let close_w = if hover { r.h } else { 0 };
    let tr = Rect::new(r.x + TV.pad, r.y, r.w - 2 * TV.pad - close_w, r.h);
    let (f, ink) = if task.focused {
        (TEXT_BOLD, t.c.fg)
    } else {
        (TEXT, t.c.soft())
    };
    let title = if task.title.is_empty() {
        "Window"
    } else {
        &task.title
    };
    widgets::text_in(c, f, tr, title, ink);
    if hover {
        let cr = Rect::new(r.right() - r.h, r.y, r.h, r.h);
        let ink = if on_close { t.c.critical } else { t.c.soft() };
        let (x, y) = cr.centre(TV.icon, TV.icon);
        icon::draw(c, "x", ICON, x, y, ink);
    }
}

/// An app asked to open, its window not there yet: outlined, muted.
fn draw_opening(c: &mut Canvas, t: &Theme, r: Rect, label: &str) {
    c.stroke_round_rect(r, TV.radius, t.c.border);
    let (_, iy) = r.centre(TV.icon, TV.icon);
    icon::draw(c, "timer", ICON, r.x + TV.pad, iy, t.c.muted);
    let tx = r.x + TV.pad + TV.icon + TV.pad / 2;
    let tr = Rect::new(tx, r.y, r.right() - tx - TV.pad, r.h);
    widgets::text_in(c, TEXT, tr, label, t.c.muted);
}

/// `hot` is the icon's colour under the pointer.
fn icon_button(c: &mut Canvas, t: &Theme, r: Rect, name: &str, hover: bool, hot: Color) {
    if hover {
        c.round_rect(r, TV.radius, t.c.surface);
    }
    let (x, y) = r.centre(TV.icon, TV.icon);
    icon::draw(c, name, ICON, x, y, if hover { hot } else { t.c.soft() });
}

/// Draws the battery right-aligned at `right`; returns its left edge.
fn battery(c: &mut Canvas, t: &Theme, right: i32, r: Rect, percent: u8, charging: bool) -> i32 {
    let low = !charging && percent <= 5;
    let label = format!("{percent}%");
    let x = widgets::text_right(
        c,
        TEXT,
        right,
        r,
        &label,
        if low { t.c.critical } else { t.c.fg },
    ) - 4;
    let bx = x - BATTERY_W - 2;
    let by = r.y + (r.h - BATTERY_H) / 2;
    let fill = if charging {
        t.c.accent
    } else if percent <= 5 {
        t.c.critical
    } else if percent <= 20 {
        t.c.warning
    } else {
        t.c.fg
    };
    c.stroke_round_rect(Rect::new(bx, by, BATTERY_W, BATTERY_H), 2, t.c.muted);
    c.fill(
        Rect::new(bx + BATTERY_W, by + (BATTERY_H - 5) / 2, 2, 5),
        t.c.muted,
    );
    let inner = BATTERY_W - 4;
    let level = ((inner * percent.min(100) as i32) + 50) / 100;
    c.fill(Rect::new(bx + 2, by + 2, level.max(1), BATTERY_H - 4), fill);
    bx
}

/// What a menu row does.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// A desktop app, by `menu::Entry::id`.
    Desktop(&'static str),
    /// A device app, by its desktop file.
    Device(String),
    /// Focus this window.
    Window(Win),
    /// The focused window's float or tile, fullscreen, close.
    Float,
    Fullscreen,
    CloseWindow,
    Stop,
}

/// A row's picture: one of our symbols, or an app's own icon.
#[derive(Clone)]
pub enum Icon {
    Symbol(String),
    Picture(Rc<Image>),
}

impl PartialEq for Icon {
    fn eq(&self, o: &Icon) -> bool {
        match (self, o) {
            (Icon::Symbol(a), Icon::Symbol(b)) => a == b,
            (Icon::Picture(a), Icon::Picture(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for Icon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Icon::Symbol(s) => write!(f, "Symbol({s})"),
            Icon::Picture(i) => write!(f, "Picture({}x{})", i.w, i.h),
        }
    }
}

impl From<&str> for Icon {
    fn from(s: &str) -> Icon {
        Icon::Symbol(s.into())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    pub icon: Icon,
    pub pick: Pick,
}

/// Rows under a label. A group starts a column, and flows into the next
/// when it runs out of room.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub title: &'static str,
    pub items: Vec<Item>,
}

/// The app menu: a search field, the groups in columns, and Stop desktop
/// across the foot with the keys that work here.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub groups: Vec<Group>,
    /// Over the rows shown, in order; Stop desktop is the one past them.
    pub selected: usize,
    pub hover: Option<usize>,
    /// The tallest it may be: the screen under the bar.
    pub max_h: i32,
    /// What was typed: only rows whose label holds it show.
    pub query: String,
}

/// Where each row of the menu sits.
struct Layout {
    w: i32,
    h: i32,
    search: Rect,
    /// Each row shown, in order, then Stop desktop.
    rows: Vec<Rect>,
    /// Group labels: their boxes and text.
    heads: Vec<(Rect, &'static str)>,
}

/// The longest query kept: past it, typing does nothing.
const MAX_QUERY: usize = 32;

impl Menu {
    pub fn new(groups: Vec<Group>, max_h: i32) -> Menu {
        Menu {
            groups,
            selected: 0,
            hover: None,
            max_h,
            query: String::new(),
        }
    }

    /// The groups as they show now: the rows that match what was typed,
    /// and only groups with any.
    fn shown(&self) -> Vec<(&'static str, Vec<&Item>)> {
        let q = self.query.to_lowercase();
        self.groups
            .iter()
            .map(|g| {
                let items = g
                    .items
                    .iter()
                    .filter(|it| q.is_empty() || it.label.to_lowercase().contains(&q))
                    .collect::<Vec<_>>();
                (g.title, items)
            })
            .filter(|(_, items)| !items.is_empty())
            .collect()
    }

    /// Rows shown, Stop desktop not counted.
    fn count(&self) -> usize {
        self.shown().iter().map(|(_, items)| items.len()).sum()
    }

    /// Rows a column holds under the search and the labels.
    fn per_col(&self) -> usize {
        let p = TV.menu_pad;
        let top = p + TV.menu_row + p;
        let foot = TV.menu_row + p;
        let room = self.max_h - top - TV.menu_head - foot - p;
        (room / TV.menu_row).max(1) as usize
    }

    fn layout_of(&self, groups: &[(&'static str, Vec<&Item>)]) -> Layout {
        let p = TV.menu_pad;
        let search = Rect::new(p, p, 0, TV.menu_row);
        let top = search.bottom() + p;
        let per_col = self.per_col();
        let mut rows = Vec::new();
        let mut heads = Vec::new();
        let mut col = 0;
        let mut tallest = 0;
        for (title, items) in groups {
            for i in 0..items.len() {
                let (c, r) = (col + i / per_col, i % per_col);
                if r == 0 {
                    let x = p + c as i32 * TV.menu_col_w;
                    let head = if i == 0 { *title } else { "" };
                    heads.push((
                        Rect::new(x + TV.pad, top, TV.menu_col_w - 2 * TV.pad, TV.menu_head),
                        head,
                    ));
                }
                tallest = tallest.max(r + 1);
                rows.push(Rect::new(
                    p + c as i32 * TV.menu_col_w,
                    top + TV.menu_head + r as i32 * TV.menu_row,
                    TV.menu_col_w,
                    TV.menu_row,
                ));
            }
            col += items.len().div_ceil(per_col);
        }
        let cols = col.max(2) as i32;
        let w = 2 * p + cols * TV.menu_col_w;
        let foot_y = top + TV.menu_head + tallest.max(1) as i32 * TV.menu_row + p;
        rows.push(Rect::new(p, foot_y, w - 2 * p, TV.menu_row));
        Layout {
            w,
            h: foot_y + TV.menu_row + p,
            search: Rect::new(p, p, w - 2 * p, TV.menu_row),
            rows,
            heads,
        }
    }

    /// The rows as they show now, in a box the size of the whole menu:
    /// typing narrows the rows, never the surface.
    fn layout(&self) -> Layout {
        let all: Vec<(&'static str, Vec<&Item>)> = self
            .groups
            .iter()
            .filter(|g| !g.items.is_empty())
            .map(|g| (g.title, g.items.iter().collect()))
            .collect();
        let full = self.layout_of(&all);
        if self.query.is_empty() {
            return full;
        }
        let mut now = self.layout_of(&self.shown());
        // Stop desktop keeps its place at the foot.
        if let (Some(stop), Some(last)) = (full.rows.last(), now.rows.last_mut()) {
            *last = *stop;
        }
        now.w = full.w;
        now.h = full.h;
        now.search = full.search;
        now
    }

    /// The menu's size in TV pixels.
    pub fn size(&self) -> (i32, i32) {
        let l = self.layout();
        (l.w, l.h)
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let l = self.layout();
        let i = l.rows.iter().position(|r| r.contains(x, y))?;
        // While searching, Stop desktop is out of reach.
        (self.query.is_empty() || i < l.rows.len() - 1).then_some(i)
    }

    pub fn pick(&self, i: usize) -> Option<Pick> {
        let n = self.count();
        if i == n {
            return self.query.is_empty().then_some(Pick::Stop);
        }
        self.shown()
            .into_iter()
            .flat_map(|(_, items)| items)
            .nth(i)
            .map(|it| it.pick.clone())
    }

    /// Up and down step through the rows, on into the next column.
    pub fn step(&mut self, dy: i32) {
        let n = self.count() as i32;
        // Stop desktop is a row past the others, but not while searching.
        let last = if self.query.is_empty() { n } else { n - 1 };
        let next = self.selected as i32 + dy;
        self.selected = next.clamp(0, last.max(0)) as usize;
    }

    /// Left and right: the row beside this one in the next column, or the
    /// nearest one there. `wrap` (Tab) goes from the last column to the
    /// first.
    pub fn column(&mut self, dx: i32, wrap: bool) {
        let l = self.layout();
        let n = self.count();
        let rows = &l.rows[..n.min(l.rows.len().saturating_sub(1))];
        let Some(cur) = rows.get(self.selected).or(rows.first()) else {
            return;
        };
        let mut xs: Vec<i32> = rows.iter().map(|r| r.x).collect();
        xs.sort_unstable();
        xs.dedup();
        let Some(at) = xs.iter().position(|&x| x == cur.x) else {
            return;
        };
        let to = at as i32 + dx;
        let to = if wrap {
            to.rem_euclid(xs.len() as i32)
        } else if (0..xs.len() as i32).contains(&to) {
            to
        } else {
            return;
        };
        let x = xs[to as usize];
        if let Some((i, _)) = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.x == x)
            .min_by_key(|(_, r)| (r.y - cur.y).abs())
        {
            self.selected = i;
        }
    }

    /// A key typed into the search: the first row that matches is picked.
    pub fn type_char(&mut self, ch: char) {
        if self.query.chars().count() < MAX_QUERY {
            self.query.push(ch);
            self.selected = 0;
            self.hover = None;
        }
    }

    pub fn backspace(&mut self) {
        if self.query.pop().is_some() {
            self.selected = 0;
            self.hover = None;
        }
    }

    pub fn draw(&self, c: &mut Canvas, t: &Theme) {
        let l = self.layout();
        let full = Rect::new(0, 0, l.w, l.h);
        c.clear(full, t.c.bg);
        c.stroke_round_rect(full, TV.radius, t.c.border);
        self.draw_search(c, t, l.search);
        for (r, title) in &l.heads {
            if !title.is_empty() {
                widgets::text_in(c, TEXT, *r, title, t.c.muted);
            }
        }
        let shown = self.shown();
        let items: Vec<&Item> = shown
            .iter()
            .flat_map(|(_, it)| it.iter().copied())
            .collect();
        let foot = l.rows.len() - 1;
        if items.is_empty() {
            let r = l.rows.first().copied().unwrap_or_default();
            let nr = Rect::new(
                r.x + TV.pad,
                l.search.bottom() + TV.menu_pad,
                l.w,
                TV.menu_row,
            );
            widgets::text_in(c, TEXT, nr, "Nothing matches", t.c.muted);
        }
        for (i, (r, it)) in l.rows.iter().zip(items.iter()).enumerate() {
            let on = i == self.selected || self.hover == Some(i);
            draw_row(c, t, *r, &it.label, &it.icon, on, false);
        }
        let sep = l.rows[foot].y - TV.menu_pad / 2 - 1;
        c.hline(TV.menu_pad, l.w - TV.menu_pad, sep, t.c.border);
        let stop_on = self.query.is_empty() && (self.selected == foot || self.hover == Some(foot));
        let stop = l.rows[foot];
        let stop_w = TV.pad * 3 + TV.icon + TEXT.measure("Stop desktop") + TV.pad;
        let icon = Icon::from("power");
        draw_row(
            c,
            t,
            Rect::new(stop.x, stop.y, stop_w, stop.h),
            "Stop desktop",
            &icon,
            stop_on,
            true,
        );
        self.draw_keys(c, t, stop);
    }

    fn draw_search(&self, c: &mut Canvas, t: &Theme, r: Rect) {
        c.round_rect(r, TV.radius, t.c.surface);
        let (_, iy) = r.centre(TV.icon, TV.icon);
        icon::draw(c, "search", ICON, r.x + TV.pad + 2, iy, t.c.muted);
        let tx = r.x + TV.pad + 2 + TV.icon + TV.pad;
        let tr = Rect::new(tx, r.y, r.right() - tx - TV.pad, r.h);
        if self.query.is_empty() {
            widgets::text_in(c, TEXT, tr, "Type to find an app", t.c.muted);
            c.fill(Rect::new(tx, r.y + r.h / 4, 2, r.h / 2), t.c.accent);
        } else {
            let end = widgets::text_in(c, TEXT, tr, &self.query, t.c.fg);
            c.fill(Rect::new(end + 1, r.y + r.h / 4, 2, r.h / 2), t.c.accent);
        }
    }

    /// The keys that work here, right-aligned in the foot.
    fn draw_keys(&self, c: &mut Canvas, t: &Theme, r: Rect) {
        let keys: [(&str, &str); 3] = [("Enter", "open"), ("Esc", "close"), ("Tab", "next column")];
        let w: i32 = keys
            .iter()
            .map(|(k, l)| pill_w(k) + TV.pad / 2 + TEXT.measure(l) + TV.pad * 2)
            .sum();
        let mut x = r.right() - w;
        for (k, label) in keys {
            x = pill(c, t, x, r, k) + TV.pad / 2;
            let lw = TEXT.measure(label);
            widgets::text_in(c, TEXT, Rect::new(x, r.y, lw, r.h), label, t.c.muted);
            x += lw + TV.pad * 2;
        }
    }
}

fn draw_row(c: &mut Canvas, t: &Theme, r: Rect, label: &str, icon: &Icon, on: bool, stop: bool) {
    if on {
        c.round_rect(r.inset(2), TV.radius, t.c.surface);
        let m = Rect::new(r.x + 2, r.y + r.h / 4, TV.mark_h, r.h / 2);
        c.fill(m, t.c.accent);
    }
    let ix = r.x + TV.pad + 2;
    match icon {
        Icon::Picture(img) => {
            let (_, iy) = r.centre(img.w, img.h);
            c.image(ix + (TV.app_icon - img.w) / 2, iy, img);
        }
        Icon::Symbol(name) => {
            let (_, iy) = r.centre(TV.icon, TV.icon);
            let tint = if stop {
                t.c.critical
            } else if on {
                t.c.accent
            } else {
                t.c.soft()
            };
            icon::draw(c, name, ICON, ix + (TV.app_icon - TV.icon) / 2, iy, tint);
        }
    }
    let tx = ix + TV.app_icon + TV.pad;
    let tr = Rect::new(tx, r.y, r.right() - tx - TV.pad, r.h);
    widgets::text_in(c, TEXT, tr, label, t.c.fg);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(tasks: &[(&str, bool)]) -> Bar {
        let mut b = Bar::new(1280);
        b.tasks = tasks
            .iter()
            .enumerate()
            .map(|(i, (title, focused))| Task {
                id: Win::Handle(0xff00_0000 + i as u32),
                title: title.to_string(),
                app_id: String::new(),
                focused: *focused,
                fullscreen: false,
                floating: false,
                urgent: false,
            })
            .collect();
        b.status = Status {
            clock: "18:42".into(),
            battery: Some((81, false)),
            net: Net::Wifi(3),
            bluetooth: true,
        };
        b
    }

    #[test]
    fn clicks_land_on_the_part_under_them() {
        let b = bar(&[("foot", true), ("Mousepad", false)]);
        assert_eq!(b.hit(TV.gap + 4, TV.bar_h / 2), Some(Part::Apps));
        let parts = b.parts();
        let (r, _) = parts
            .iter()
            .find(|(_, p)| *p == Part::Task(Win::Handle(0xff00_0001)))
            .unwrap();
        assert_eq!(
            b.hit(r.x + 4, r.y + 4),
            Some(Part::Task(Win::Handle(0xff00_0001)))
        );
        assert_eq!(
            b.hit(r.right() - 4, r.y + 4),
            Some(Part::CloseTask(Win::Handle(0xff00_0001))),
            "the close mark wins over its button"
        );
        assert!(parts.iter().any(|(_, p)| *p == Part::Float));
        // Nothing focused: no window controls.
        let none = bar(&[("foot", false)]);
        assert!(!none.parts().iter().any(|(_, p)| *p == Part::Close));
    }

    #[test]
    fn buttons_shrink_to_fit_and_stop_at_their_floor() {
        let many: Vec<(String, bool)> = (0..40).map(|i| (format!("w{i}"), false)).collect();
        let refs: Vec<(&str, bool)> = many.iter().map(|(s, f)| (s.as_str(), *f)).collect();
        let b = bar(&refs);
        let tasks: Vec<Rect> = b
            .parts()
            .into_iter()
            .filter(|(_, p)| matches!(p, Part::Task(_)))
            .map(|(r, _)| r)
            .collect();
        assert!(tasks.len() < 40, "the rest don't fit");
        assert!(tasks.iter().all(|r| r.w >= TV.task_min));
        let last = tasks.last().unwrap();
        assert!(last.right() < 1280 - b.status_w(), "clear of the status");
    }

    #[test]
    fn an_app_opening_shares_the_windows_room() {
        let mut b = bar(&[("foot", false)]);
        let (alone, _) = b.task_slots();
        b.opening.push("Browser".into());
        let (shared, fit) = b.task_slots();
        assert!(shared <= alone && fit >= 2);
        // Opening isn't a part: nothing to click yet.
        assert_eq!(
            b.parts()
                .iter()
                .filter(|(_, p)| matches!(p, Part::Task(_)))
                .count(),
            1
        );
    }

    fn menu() -> Menu {
        let item = |label: &str, pick: Pick| Item {
            label: label.into(),
            icon: "file".into(),
            pick,
        };
        let device = (0..30)
            .map(|i| item(&format!("App {i}"), Pick::Device(format!("a{i}.desktop"))))
            .collect();
        Menu::new(
            vec![
                Group {
                    title: "Desktop",
                    items: vec![
                        item("Terminal", Pick::Desktop("foot")),
                        item("Text editor", Pick::Desktop("mousepad")),
                    ],
                },
                Group {
                    title: "Device",
                    items: device,
                },
            ],
            688,
        )
    }

    #[test]
    fn the_menu_flows_into_columns_and_fits_under_the_bar() {
        let m = menu();
        let (w, h) = m.size();
        assert!(h <= 688);
        assert_eq!(
            w,
            2 * TV.menu_pad + 3 * TV.menu_col_w,
            "one column, then two"
        );
        assert_eq!(m.pick(0), Some(Pick::Desktop("foot")));
        assert_eq!(m.pick(32), Some(Pick::Stop));
        assert_eq!(m.pick(33), None);
    }

    #[test]
    fn keys_step_rows_and_columns() {
        let mut m = menu();
        m.step(1);
        assert_eq!(m.selected, 1);
        // The short Desktop column's second row: beside it, the Device
        // column's second row.
        m.column(1, false);
        assert_eq!(m.pick(m.selected), Some(Pick::Device("a1.desktop".into())));
        m.column(1, false);
        let per = m.per_col();
        assert_eq!(
            m.pick(m.selected),
            Some(Pick::Device(format!("a{}.desktop", per + 1)))
        );
        // Past the last column: Right stays, Tab comes round.
        let here = m.selected;
        m.column(1, false);
        assert_eq!(m.selected, here);
        m.column(1, true);
        assert_eq!(m.pick(m.selected), Some(Pick::Desktop("mousepad")));
        m.step(100);
        assert_eq!(m.pick(m.selected), Some(Pick::Stop));
        m.step(-100);
        assert_eq!(m.selected, 0);
    }

    #[test]
    fn typing_narrows_the_rows_and_enter_opens_the_first() {
        let mut m = menu();
        let size = m.size();
        for ch in "text".chars() {
            m.type_char(ch);
        }
        assert_eq!(m.count(), 1);
        assert_eq!(m.pick(m.selected), Some(Pick::Desktop("mousepad")));
        assert_eq!(m.size(), size, "the surface keeps its size");
        // Searching, Stop desktop is out of reach.
        m.step(100);
        assert_eq!(m.pick(m.selected), Some(Pick::Desktop("mousepad")));
        m.type_char('z');
        assert_eq!(m.count(), 0);
        assert_eq!(m.pick(m.selected), None, "Enter on nothing does nothing");
        m.backspace();
        assert_eq!(m.count(), 1);
        for _ in 0..4 {
            m.backspace();
        }
        assert_eq!(m.count(), 32);
    }

    #[test]
    fn a_row_click_finds_its_item() {
        let m = menu();
        let l = m.layout();
        let r = l.rows[2];
        assert_eq!(m.hit(r.x + 3, r.y + 3), Some(2));
        let stop = l.rows.last().unwrap();
        assert_eq!(
            m.pick(m.hit(stop.x + 3, stop.y + 3).unwrap()),
            Some(Pick::Stop)
        );
    }
}
