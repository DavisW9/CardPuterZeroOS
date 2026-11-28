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

use crate::tree::{ConId, Layout};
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
const STATUS_GAP: i32 = 16;
/// Between windows' buttons.
const TASK_GAP: i32 = 6;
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
    /// A workspace by number.
    Ws(i32),
    /// The layout the focused window sits in.
    Layout,
    Task(Win),
    /// The close mark on a window's button.
    CloseTask(Win),
    Clock,
    Power,
}

/// A workspace button: 1 to 4, and the one shown if past them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WsButton {
    pub num: i32,
    pub windows: bool,
    pub urgent: bool,
}

/// The workspaces the bar always offers.
pub const WORKSPACES: i32 = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub width: i32,
    pub tasks: Vec<Task>,
    /// Apps asked to open whose window hasn't come yet.
    pub opening: Vec<String>,
    pub status: Status,
    /// From sway's tree; none without its IPC, and then no workspaces or
    /// layout show.
    pub workspaces: Vec<WsButton>,
    pub current: i32,
    pub layout: Option<Layout>,
    /// Where the device's keys go: the TV (true) or the panel. None hides
    /// the marker.
    pub keys_on_tv: Option<bool>,
    /// Under the pointer.
    pub hover: Option<Part>,
    pub menu_open: bool,
    /// The part whose small menu is open.
    pub popup: Option<Part>,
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

/// A workspace's button: square to the button's height.
fn ws_w() -> i32 {
    TV.bar_h * 3 / 4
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
    c.stroke_round_rect(pr, TV.radius, t.c.border);
    widgets::text_in(
        c,
        TEXT,
        Rect::new(x + TV.pad, pr.y, w - 2 * TV.pad, h),
        key,
        t.c.fg,
    );
    x + w
}

/// The layout's picture.
pub fn layout_icon(l: Layout) -> &'static str {
    match l {
        Layout::SplitH => "columns-2",
        Layout::SplitV => "rows-2",
        Layout::Stacked => "rows-3",
        Layout::Tabbed => "panel-top",
    }
}

impl Bar {
    pub fn new(width: i32) -> Bar {
        Bar {
            width,
            tasks: Vec::new(),
            opening: Vec::new(),
            status: Status::default(),
            workspaces: Vec::new(),
            current: 1,
            layout: None,
            keys_on_tv: None,
            hover: None,
            menu_open: false,
            popup: None,
        }
    }

    pub fn focused(&self) -> Option<&Task> {
        self.tasks.iter().find(|t| t.focused)
    }

    /// The workspaces to offer: 1 to 4, and the one shown if past them.
    pub fn ws_buttons(&self) -> Vec<WsButton> {
        if self.layout.is_none() {
            return Vec::new();
        }
        let mut nums: Vec<i32> = (1..=WORKSPACES).collect();
        if self.current > WORKSPACES {
            nums.push(self.current);
        }
        nums.iter()
            .map(|&n| {
                self.workspaces
                    .iter()
                    .find(|w| w.num == n)
                    .copied()
                    .unwrap_or(WsButton {
                        num: n,
                        windows: false,
                        urgent: false,
                    })
            })
            .collect()
    }

    fn clock_w(&self) -> i32 {
        TEXT_BOLD.measure(&self.status.clock) + 2 * TV.pad
    }

    /// The clock and power buttons at the right end, and the status
    /// before them: their width together.
    fn status_w(&self) -> i32 {
        let s = &self.status;
        let mut w = icon_w() + TV.gap + self.clock_w();
        if let Some((p, _)) = s.battery {
            w += STATUS_GAP + BATTERY_W + 2 + 4 + TEXT.measure(&format!("{p}%"));
        }
        // The network, and Bluetooth on or off.
        w += 2 * (STATUS_GAP + TV.icon);
        if self.keys_on_tv.is_some() {
            w += STATUS_GAP + TV.icon;
        }
        w
    }

    /// Where windows' buttons go: after Apps, the workspaces and the
    /// layout; before the controls.
    fn task_area(&self) -> (i32, i32) {
        let right = self.width - TV.gap - self.status_w() - TV.section;
        let mut left = TV.gap + apps_w() + TV.section;
        let n = self.ws_buttons().len() as i32;
        if n > 0 {
            left += n * (ws_w() + TV.gap) + TV.gap + icon_w() + TV.section;
        }
        (left, right)
    }

    /// The width each window's button takes, and how many fit.
    fn task_slots(&self) -> (i32, usize) {
        let (left, right) = self.task_area();
        let room = (right - left).max(0);
        let n = (self.tasks.len() + self.opening.len()) as i32;
        if n == 0 {
            return (0, 0);
        }
        let w = (room / n - TASK_GAP).clamp(TV.task_min, TV.task_w);
        (w, ((room + TASK_GAP) / (w + TASK_GAP)).max(0) as usize)
    }

    /// Every part's box, the close marks before the buttons they sit on.
    pub fn parts(&self) -> Vec<(Rect, Part)> {
        let mut out = vec![(button(TV.gap, apps_w()), Part::Apps)];
        let mut x = TV.gap + apps_w() + TV.section;
        let ws = self.ws_buttons();
        if !ws.is_empty() {
            for w in &ws {
                out.push((button(x, ws_w()), Part::Ws(w.num)));
                x += ws_w() + TV.gap;
            }
            x += TV.gap;
            out.push((button(x, icon_w()), Part::Layout));
        }
        let right = self.width - TV.gap;
        out.push((button(right - icon_w(), icon_w()), Part::Power));
        let clock_x = right - icon_w() - TV.gap - self.clock_w();
        out.push((button(clock_x, self.clock_w()), Part::Clock));
        let (w, fit) = self.task_slots();
        let mut x = self.task_area().0;
        for t in self.tasks.iter().take(fit) {
            let r = button(x, w);
            let c = r.h;
            out.push((Rect::new(r.right() - c, r.y, c, r.h), Part::CloseTask(t.id)));
            out.push((r, Part::Task(t.id)));
            x += w + TASK_GAP;
        }
        out
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Part> {
        self.parts()
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, p)| p)
    }

    /// Where a part sits: for a small menu to open under it.
    pub fn rect_of(&self, part: Part) -> Option<Rect> {
        self.parts()
            .into_iter()
            .find(|(_, p)| *p == part)
            .map(|(r, _)| r)
    }

    /// The window after or before the focused one on this workspace.
    pub fn next_task(&self, step: i32) -> Option<Win> {
        let n = self.tasks.len() as i32;
        if n == 0 {
            return None;
        }
        let at = self
            .tasks
            .iter()
            .position(|t| t.focused)
            .map_or(-1, |i| i as i32);
        let i = (at + step).rem_euclid(n);
        Some(self.tasks[i as usize].id)
    }

    pub fn draw(&self, c: &mut Canvas, t: &Theme) {
        let full = Rect::new(0, 0, self.width, TV.bar_h);
        c.clear(full, t.c.bg);
        c.hline(0, self.width, TV.bar_h - 1, t.c.border);
        let parts = self.parts();
        let hovered = |p: Part| self.hover == Some(p) || self.popup == Some(p);
        let ws = self.ws_buttons();
        let mut shown = 0;
        for (r, part) in &parts {
            match *part {
                Part::Apps => self.draw_apps(c, t, *r),
                Part::Ws(n) => {
                    if let Some(w) = ws.iter().find(|w| w.num == n) {
                        draw_ws(c, t, *r, w, n == self.current, hovered(*part));
                    }
                }
                Part::Layout => {
                    if let Some(l) = self.layout {
                        icon_button(c, t, *r, layout_icon(l), hovered(*part), t.c.fg, false);
                    }
                }
                Part::Task(id) => {
                    let Some(task) = self.tasks.iter().find(|x| x.id == id) else {
                        continue;
                    };
                    let close = self.hover == Some(Part::CloseTask(id));
                    draw_task(c, t, *r, task, hovered(*part) || close, close);
                    shown += 1;
                }
                Part::CloseTask(_) => {}
                Part::Clock => {
                    if hovered(*part) {
                        c.round_rect(*r, TV.radius, t.c.surface);
                    }
                    widgets::text_centre(c, TEXT_BOLD, *r, &self.status.clock, t.c.fg);
                }
                Part::Power => icon_button(c, t, *r, "power", hovered(*part), t.c.critical, false),
            }
        }
        let (w, fit) = self.task_slots();
        let (left, _) = self.task_area();
        for (i, label) in self.opening.iter().enumerate() {
            let slot = shown + i;
            if slot >= fit {
                break;
            }
            let r = button(left + slot as i32 * (w + TASK_GAP), w);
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

    /// Bluetooth, the network and the battery, right to left before the
    /// clock; then where the keys go.
    fn draw_status(&self, c: &mut Canvas, t: &Theme) {
        let s = &self.status;
        let r = Rect::new(0, 0, self.width, TV.bar_h - 1);
        let mut x = self.width - TV.gap - icon_w() - TV.gap - self.clock_w();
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
        x -= STATUS_GAP + TV.icon;
        let bt = if s.bluetooth { t.c.fg } else { t.c.border };
        icon::draw(c, "bluetooth", ICON, x, iy, bt);
        if let Some(tv) = self.keys_on_tv {
            x -= STATUS_GAP + TV.icon;
            let ink = if tv { t.c.accent } else { t.c.muted };
            icon::draw(c, "keyboard", ICON, x, iy, ink);
        }
    }
}

/// A workspace: its number, filled when it has windows, accent when shown.
fn draw_ws(c: &mut Canvas, t: &Theme, r: Rect, w: &WsButton, current: bool, hover: bool) {
    let label = w.num.to_string();
    let (fill, ink) = if current {
        (Some(t.c.accent), t.c.accent_fg)
    } else if w.windows || hover {
        (Some(t.c.surface), t.c.fg)
    } else {
        (None, t.c.muted)
    };
    if let Some(f) = fill {
        c.round_rect(r, TV.radius, f);
    }
    let ink = if w.urgent && !current {
        t.c.critical
    } else {
        ink
    };
    widgets::text_centre(c, TEXT_BOLD, r, &label, ink);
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

/// `hot` is the icon's colour under the pointer; `on` marks a state that
/// holds, as a floating window.
fn icon_button(c: &mut Canvas, t: &Theme, r: Rect, name: &str, hover: bool, hot: Color, on: bool) {
    if hover || on {
        c.round_rect(r, TV.radius, t.c.surface);
    }
    let ink = if hover {
        hot
    } else if on {
        t.c.accent
    } else {
        t.c.soft()
    };
    let (x, y) = r.centre(TV.icon, TV.icon);
    icon::draw(c, name, ICON, x, y, ink);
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
    /// Open the folded group, by its place.
    Unfold(usize),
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
    /// Shown as one row that opens it, until opened; typing still finds
    /// its rows. The device's own apps start so, under the desktop's.
    pub folded: bool,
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
    /// The row each folded group shows, by group.
    folds: Vec<Item>,
}

/// Where each row of the menu sits.
struct Rows {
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
        let folds = groups
            .iter()
            .enumerate()
            .map(|(i, g)| Item {
                label: format!("Show all {}", g.items.len()),
                icon: "chevron-down".into(),
                pick: Pick::Unfold(i),
            })
            .collect();
        Menu {
            folds,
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
            .enumerate()
            .map(|(gi, g)| {
                if g.folded && q.is_empty() {
                    return (g.title, vec![&self.folds[gi]]);
                }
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

    fn layout_of(&self, groups: &[(&'static str, Vec<&Item>)]) -> Rows {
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
        Rows {
            w,
            h: foot_y + TV.menu_row + p,
            search: Rect::new(p, p, w - 2 * p, TV.menu_row),
            rows,
            heads,
        }
    }

    /// The rows as they show now, in a box the size of the menu with
    /// nothing typed: typing narrows the rows, and grows the box only for
    /// a folded group's rows it finds.
    fn layout(&self) -> Rows {
        let all: Vec<(&'static str, Vec<&Item>)> = self
            .groups
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.items.is_empty())
            .map(|(gi, g)| {
                if g.folded {
                    (g.title, vec![&self.folds[gi]])
                } else {
                    (g.title, g.items.iter().collect())
                }
            })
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
        now.w = now.w.max(full.w);
        now.h = now.h.max(full.h);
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
        self.draw_keys(c, t, stop, stop.x + stop_w + TV.section);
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
    /// The keys that work here, right-aligned on the foot, as many as fit
    /// right of `left`: the last go first when the menu is narrow.
    fn draw_keys(&self, c: &mut Canvas, t: &Theme, r: Rect, left: i32) {
        let all: [(&str, &str); 3] = [("Enter", "open"), ("Esc", "close"), ("Tab", "next column")];
        let width = |k: &str, l: &str| pill_w(k) + TV.pad / 2 + TEXT.measure(l) + TV.pad * 2;
        let mut n = all.len();
        while n > 0 && all[..n].iter().map(|(k, l)| width(k, l)).sum::<i32>() > r.right() - left {
            n -= 1;
        }
        let w: i32 = all[..n].iter().map(|(k, l)| width(k, l)).sum();
        let mut x = r.right() - w;
        for (k, label) in &all[..n] {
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

/// What a row of a small menu does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    Float(Win),
    Fullscreen(Win),
    MoveTo(Win, i32),
    Close(Win),
    Layout(Layout),
    Lock,
    Stop,
}

/// A row of a small menu. One with no act only says something: the date.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub label: String,
    pub icon: &'static str,
    pub act: Option<Act>,
    /// A state that holds: a floating window's Float, the layout in use.
    pub on: bool,
    /// Ends something: drawn in `critical`.
    pub danger: bool,
}

/// A small menu under a bar button: a window's actions, the layouts, the
/// date, or power. The arrows, Enter and Esc work in it, as the mouse does.
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    pub rows: Vec<Row>,
    pub selected: usize,
    pub hover: Option<usize>,
}

impl List {
    pub fn new(rows: Vec<Row>) -> List {
        let selected = rows.iter().position(|r| r.act.is_some()).unwrap_or(0);
        List {
            rows,
            selected,
            hover: None,
        }
    }

    pub fn size(&self) -> (i32, i32) {
        let text = self
            .rows
            .iter()
            .map(|r| TEXT.measure(&r.label))
            .max()
            .unwrap_or(0);
        let w =
            (TV.menu_pad * 2 + TV.pad * 3 + TV.icon * 2 + text + TV.pad).max(TV.menu_col_w * 3 / 4);
        let h = TV.menu_pad * 2 + self.rows.len() as i32 * TV.menu_row;
        (w, h)
    }

    fn row_rect(&self, i: usize) -> Rect {
        let (w, _) = self.size();
        Rect::new(
            TV.menu_pad,
            TV.menu_pad + i as i32 * TV.menu_row,
            w - 2 * TV.menu_pad,
            TV.menu_row,
        )
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.rows.len()).find(|&i| self.row_rect(i).contains(x, y))
    }

    /// Up or down to the next row that does something.
    pub fn step(&mut self, dy: i32) {
        let n = self.rows.len() as i32;
        let mut i = self.selected as i32;
        for _ in 0..n {
            i = (i + dy).rem_euclid(n.max(1));
            if self.rows.get(i as usize).is_some_and(|r| r.act.is_some()) {
                self.selected = i as usize;
                return;
            }
        }
    }

    pub fn act(&self, i: usize) -> Option<Act> {
        self.rows.get(i).and_then(|r| r.act)
    }

    pub fn draw(&self, c: &mut Canvas, t: &Theme) {
        let (w, h) = self.size();
        let full = Rect::new(0, 0, w, h);
        c.clear(full, t.c.bg);
        c.stroke_round_rect(full, TV.radius, t.c.border);
        for (i, row) in self.rows.iter().enumerate() {
            let r = self.row_rect(i);
            let live = row.act.is_some();
            let sel = live && (i == self.selected || self.hover == Some(i));
            if sel {
                c.round_rect(r.inset(2), TV.radius, t.c.surface);
                let m = Rect::new(r.x + 2, r.y + r.h / 4, TV.mark_h, r.h / 2);
                c.fill(m, t.c.accent);
            }
            let (_, iy) = r.centre(TV.icon, TV.icon);
            let tint = if row.danger {
                t.c.critical
            } else if sel || row.on {
                t.c.accent
            } else {
                t.c.soft()
            };
            icon::draw(c, row.icon, ICON, r.x + TV.pad + 2, iy, tint);
            let tx = r.x + TV.pad * 2 + 2 + TV.icon;
            let right = if row.on { TV.icon + TV.pad } else { 0 };
            let tr = Rect::new(tx, r.y, r.right() - tx - TV.pad - right, r.h);
            let ink = if live { t.c.fg } else { t.c.soft() };
            widgets::text_in(c, TEXT, tr, &row.label, ink);
            if row.on {
                icon::draw(
                    c,
                    "check",
                    ICON,
                    r.right() - TV.pad - TV.icon,
                    iy,
                    t.c.accent,
                );
            }
        }
    }
}

/// A row's maker, for the menus below.
fn row(label: impl Into<String>, icon: &'static str, act: Act) -> Row {
    Row {
        label: label.into(),
        icon,
        act: Some(act),
        on: false,
        danger: false,
    }
}

/// A window's own menu: float or tile, full screen, move it, close it.
pub fn window_menu(task: &Task, current: i32, workspaces: bool) -> List {
    let mut rows = vec![
        Row {
            on: task.floating,
            ..row("Float", "copy", Act::Float(task.id))
        },
        Row {
            on: task.fullscreen,
            ..row("Full screen", "maximize", Act::Fullscreen(task.id))
        },
    ];
    if workspaces {
        for n in (1..=WORKSPACES).filter(|&n| n != current) {
            rows.push(row(
                format!("Move to workspace {n}"),
                "arrow-right",
                Act::MoveTo(task.id, n),
            ));
        }
    }
    rows.push(Row {
        danger: true,
        ..row("Close", "x", Act::Close(task.id))
    });
    List::new(rows)
}

/// The layouts the focused window can sit in, the one in use marked.
pub fn layout_menu(now: Layout) -> List {
    let rows = [
        (Layout::SplitH, "Side by side"),
        (Layout::SplitV, "Above and below"),
        (Layout::Stacked, "Stacked"),
        (Layout::Tabbed, "Tabbed"),
    ]
    .into_iter()
    .map(|(l, label)| Row {
        on: l == now,
        ..row(label, layout_icon(l), Act::Layout(l))
    })
    .collect();
    List::new(rows)
}

/// The date, under the clock.
pub fn date_menu(date: &str) -> List {
    List::new(vec![Row {
        label: date.into(),
        icon: "calendar",
        act: None,
        on: false,
        danger: false,
    }])
}

/// Lock and Stop desktop, under the power button.
pub fn power_menu() -> List {
    List::new(vec![
        row("Lock", "lock", Act::Lock),
        Row {
            danger: true,
            ..row("Stop desktop", "power", Act::Stop)
        },
    ])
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
        assert_eq!(b.hit(TV.gap + 4, TV.bar_h / 2), Some(Part::Apps));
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
                    folded: false,
                },
                Group {
                    title: "Device",
                    items: device,
                    folded: false,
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

    fn with_sway(mut b: Bar) -> Bar {
        b.layout = Some(Layout::Tabbed);
        b.current = 2;
        b.workspaces = vec![
            WsButton {
                num: 1,
                windows: true,
                urgent: true,
            },
            WsButton {
                num: 2,
                windows: true,
                urgent: false,
            },
        ];
        b
    }

    #[test]
    fn workspaces_and_layout_show_only_with_sways_tree() {
        let b = bar(&[("foot", true)]);
        assert!(b.ws_buttons().is_empty());
        assert!(!b.parts().iter().any(|(_, p)| *p == Part::Layout));
        let b = with_sway(b);
        let nums: Vec<(i32, bool)> = b.ws_buttons().iter().map(|w| (w.num, w.windows)).collect();
        assert_eq!(nums, [(1, true), (2, true), (3, false), (4, false)]);
        let r = b.rect_of(Part::Ws(3)).unwrap();
        assert_eq!(b.hit(r.x + 2, r.y + 2), Some(Part::Ws(3)));
        assert!(b.rect_of(Part::Layout).is_some());
        // Past 4, the one shown joins them.
        let mut far = b.clone();
        far.current = 7;
        assert_eq!(far.ws_buttons().last().map(|w| w.num), Some(7));
    }

    #[test]
    fn the_clock_and_power_sit_at_the_right_end() {
        let b = bar(&[("foot", true)]);
        let power = b.rect_of(Part::Power).unwrap();
        let clock = b.rect_of(Part::Clock).unwrap();
        assert!(power.right() <= b.width && power.right() > b.width - 2 * TV.gap);
        assert!(clock.right() < power.x);
        let last = b
            .parts()
            .into_iter()
            .filter(|(_, p)| matches!(p, Part::Task(_)))
            .map(|(r, _)| r.right())
            .max()
            .unwrap();
        assert!(last + TV.section <= clock.x, "windows clear of the status");
    }

    #[test]
    fn scroll_steps_focus_round_the_windows() {
        let b = bar(&[("a", false), ("b", true), ("c", false)]);
        assert_eq!(b.next_task(1), Some(b.tasks[2].id));
        assert_eq!(b.next_task(-1), Some(b.tasks[0].id));
        let end = bar(&[("a", false), ("b", true)]);
        assert_eq!(
            end.next_task(1),
            Some(end.tasks[0].id),
            "round to the first"
        );
    }

    #[test]
    fn a_windows_menu_moves_it_elsewhere_and_marks_its_state() {
        let mut t = bar(&[("foot", true)]).tasks[0].clone();
        t.floating = true;
        let m = window_menu(&t, 2, true);
        let labels: Vec<&str> = m.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Float",
                "Full screen",
                "Move to workspace 1",
                "Move to workspace 3",
                "Move to workspace 4",
                "Close"
            ]
        );
        assert!(m.rows[0].on && !m.rows[1].on);
        assert_eq!(m.act(2), Some(Act::MoveTo(t.id, 1)));
        // Without sway's tree, no workspaces to move to.
        assert_eq!(window_menu(&t, 1, false).rows.len(), 3);
    }

    #[test]
    fn lists_step_past_rows_that_only_say_something() {
        let mut m = List::new(vec![
            Row {
                label: "Saturday".into(),
                icon: "calendar",
                act: None,
                on: false,
                danger: false,
            },
            row("Lock", "lock", Act::Lock),
            row("Stop", "power", Act::Stop),
        ]);
        assert_eq!(m.selected, 1, "the first that does something");
        m.step(1);
        assert_eq!(m.selected, 2);
        m.step(1);
        assert_eq!(m.selected, 1, "round, past the date");
        assert_eq!(
            layout_menu(Layout::Stacked)
                .rows
                .iter()
                .filter(|r| r.on)
                .count(),
            1
        );
        let (w, h) = power_menu().size();
        assert!(w > 0 && h == 2 * TV.menu_pad + 2 * TV.menu_row);
    }

    #[test]
    fn a_folded_group_is_one_row_until_opened_and_typing_still_finds_it() {
        let mut m = menu();
        let open = m.size();
        m.groups[1].folded = true;
        let (w, h) = m.size();
        assert!(w <= open.0 && h < open.1, "folded, the menu is smaller");
        assert_eq!(m.pick(2), Some(Pick::Unfold(1)), "two apps, then the fold");
        assert_eq!(m.pick(3), Some(Pick::Stop));
        for ch in "app 2".chars() {
            m.type_char(ch);
        }
        assert!(
            matches!(m.pick(0), Some(Pick::Device(_))),
            "found under the fold"
        );
        m.query.clear();
        m.groups[1].folded = false;
        assert_eq!(m.size(), open);
    }
}
