//! The top bar on the TV and its app menu: what each shows, where each
//! part sits, and their pictures, drawn with gh0st-ui at TV size. Pure:
//! `real.rs` shows the pictures in layer-shell surfaces and turns the
//! parts clicked into actions.
//!
//! The bar, left to right: Apps, a button for each window (the focused one
//! marked, a close mark under the pointer), then the focused window's
//! float, fullscreen and close, then Bluetooth, the network, the battery
//! and the clock.

use crate::tv::WindowId;
use gh0st_core::status::Net;
use gh0st_ui::canvas::Canvas;
use gh0st_ui::color::Color;
use gh0st_ui::font::Font;
use gh0st_ui::geom::Rect;
use gh0st_ui::icon::{self, IconSize};
use gh0st_ui::theme::{TV, Theme};
use gh0st_ui::widgets::{self, LOGO};

const TEXT: Font = TV.text;
const TEXT_BOLD: Font = TV.text_bold;
const ICON: IconSize = IconSize::Bar;
/// Between status items.
const STATUS_GAP: i32 = 14;
const BATTERY_W: i32 = 22;
const BATTERY_H: i32 = 11;

/// A window, as its button shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: WindowId,
    pub title: String,
    pub focused: bool,
    pub fullscreen: bool,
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
    Task(WindowId),
    /// The close mark on a window's button.
    CloseTask(WindowId),
    /// The focused window's controls.
    Float,
    Fullscreen,
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub width: i32,
    pub tasks: Vec<Task>,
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

impl Bar {
    pub fn new(width: i32) -> Bar {
        Bar {
            width,
            tasks: Vec::new(),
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

    /// Every part's box, the close marks before the buttons they sit on.
    pub fn parts(&self) -> Vec<(Rect, Part)> {
        let mut out = vec![(button(TV.gap, apps_w()), Part::Apps)];
        let mut right = self.width - TV.pad - self.status_w() - 2 * STATUS_GAP;
        if self.focused().is_some() {
            for p in [Part::Close, Part::Fullscreen, Part::Float] {
                right -= icon_w();
                out.push((button(right, icon_w()), p));
                right -= TV.gap / 2;
            }
            right -= TV.gap * 2;
        }
        let left = TV.gap + apps_w() + TV.gap * 3;
        let room = (right - left).max(0);
        let n = self.tasks.len() as i32;
        if n == 0 {
            return out;
        }
        let w = (room / n - TV.gap).clamp(TV.task_min, TV.task_w);
        let fit = ((room + TV.gap) / (w + TV.gap)).max(0) as usize;
        let mut x = left;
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
        for (r, part) in &parts {
            match *part {
                Part::Apps => self.draw_apps(c, t, *r),
                Part::Task(id) => {
                    let Some(task) = self.tasks.iter().find(|x| x.id == id) else {
                        continue;
                    };
                    let close = hovered(Part::CloseTask(id));
                    draw_task(c, t, *r, task, hovered(*part) || close, close);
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
        self.draw_status(c, t);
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

/// What a menu row opens.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// A desktop app, by `menu::Entry::id`.
    Desktop(&'static str),
    /// A device app, by its desktop file.
    Device(String),
    Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    pub icon: String,
    pub pick: Pick,
}

/// Rows under a label. A group starts a column, and flows into the next
/// when it runs out of room.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub title: &'static str,
    pub items: Vec<Item>,
}

/// The app menu: the groups in columns, and Stop desktop across the foot.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub groups: Vec<Group>,
    /// Over the items in order, Stop desktop last.
    pub selected: usize,
    pub hover: Option<usize>,
    /// The tallest it may be: the screen under the bar.
    pub max_h: i32,
}

/// Where each row of the menu sits.
struct Layout {
    w: i32,
    h: i32,
    /// Each item's box, in order, Stop desktop last.
    rows: Vec<Rect>,
    /// Group labels: their boxes and text.
    heads: Vec<(Rect, &'static str)>,
    /// Rows a column holds.
    per_col: usize,
}

impl Menu {
    pub fn new(groups: Vec<Group>, max_h: i32) -> Menu {
        Menu {
            groups,
            selected: 0,
            hover: None,
            max_h,
        }
    }

    fn count(&self) -> usize {
        self.groups.iter().map(|g| g.items.len()).sum::<usize>() + 1
    }

    fn layout(&self) -> Layout {
        let p = TV.menu_pad;
        let foot = TV.menu_row + p;
        let room = self.max_h - 2 * p - TV.menu_head - foot;
        let per_col = (room / TV.menu_row).max(1) as usize;
        let mut rows = Vec::new();
        let mut heads = Vec::new();
        let mut col = 0;
        let mut tallest = 0;
        for g in self.groups.iter().filter(|g| !g.items.is_empty()) {
            for (i, _) in g.items.iter().enumerate() {
                let (c, r) = (col + i / per_col, i % per_col);
                if r == 0 {
                    let x = p + c as i32 * TV.menu_col_w;
                    let head = if i == 0 { g.title } else { "" };
                    heads.push((
                        Rect::new(x + TV.pad, p, TV.menu_col_w - 2 * TV.pad, TV.menu_head),
                        head,
                    ));
                }
                tallest = tallest.max(r + 1);
                rows.push(Rect::new(
                    p + c as i32 * TV.menu_col_w,
                    p + TV.menu_head + r as i32 * TV.menu_row,
                    TV.menu_col_w,
                    TV.menu_row,
                ));
            }
            col += g.items.len().div_ceil(per_col);
        }
        let cols = col.max(1) as i32;
        let w = 2 * p + cols * TV.menu_col_w;
        let foot_y = p + TV.menu_head + tallest as i32 * TV.menu_row + p;
        rows.push(Rect::new(p, foot_y, w - 2 * p, TV.menu_row));
        Layout {
            w,
            h: foot_y + TV.menu_row + p,
            rows,
            heads,
            per_col,
        }
    }

    /// The menu's size in TV pixels.
    pub fn size(&self) -> (i32, i32) {
        let l = self.layout();
        (l.w, l.h)
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.layout().rows.iter().position(|r| r.contains(x, y))
    }

    pub fn pick(&self, i: usize) -> Option<Pick> {
        if i + 1 == self.count() {
            return Some(Pick::Stop);
        }
        self.groups
            .iter()
            .flat_map(|g| g.items.iter())
            .nth(i)
            .map(|it| it.pick.clone())
    }

    /// Up and down step through the rows; left and right move a column.
    pub fn step(&mut self, dx: i32, dy: i32) {
        let n = self.count() as i32;
        let per_col = self.layout().per_col as i32;
        let next = self.selected as i32 + dy + dx * per_col;
        self.selected = next.clamp(0, n - 1) as usize;
    }

    pub fn draw(&self, c: &mut Canvas, t: &Theme) {
        let l = self.layout();
        let full = Rect::new(0, 0, l.w, l.h);
        c.clear(full, t.c.bg);
        c.stroke_round_rect(full, TV.radius, t.c.border);
        for (r, title) in &l.heads {
            if !title.is_empty() {
                widgets::text_in(c, TEXT, *r, title, t.c.muted);
            }
        }
        let items = self.groups.iter().flat_map(|g| g.items.iter());
        let stop = Item {
            label: "Stop desktop".into(),
            icon: "power".into(),
            pick: Pick::Stop,
        };
        let foot = l.rows.len() - 1;
        let sep = l.rows[foot].y - TV.menu_pad / 2 - 1;
        c.hline(TV.menu_pad, l.w - TV.menu_pad, sep, t.c.border);
        for (i, (r, it)) in l
            .rows
            .iter()
            .zip(items.chain(std::iter::once(&stop)))
            .enumerate()
        {
            let on = i == self.selected || self.hover == Some(i);
            if on {
                c.round_rect(r.inset(2), TV.radius, t.c.surface);
            }
            let (_, iy) = r.centre(TV.icon, TV.icon);
            let tint = if i == foot {
                t.c.critical
            } else if on {
                t.c.accent
            } else {
                t.c.soft()
            };
            icon::draw(c, &it.icon, ICON, r.x + TV.pad + 2, iy, tint);
            let tx = r.x + TV.pad + 2 + TV.icon + TV.pad;
            let tr = Rect::new(tx, r.y, r.right() - tx - TV.pad, r.h);
            widgets::text_in(c, TEXT, tr, &it.label, t.c.fg);
        }
    }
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
                id: 0xff00_0000 + i as u32,
                title: title.to_string(),
                focused: *focused,
                fullscreen: false,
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
            .find(|(_, p)| *p == Part::Task(0xff00_0001))
            .unwrap();
        assert_eq!(b.hit(r.x + 4, r.y + 4), Some(Part::Task(0xff00_0001)));
        assert_eq!(
            b.hit(r.right() - 4, r.y + 4),
            Some(Part::CloseTask(0xff00_0001)),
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
                    items: vec![item("Terminal", Pick::Desktop("foot"))],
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
        assert_eq!(m.pick(31), Some(Pick::Stop));
        assert_eq!(m.pick(32), None);
    }

    #[test]
    fn keys_step_rows_and_columns() {
        let mut m = menu();
        m.step(0, 1);
        assert_eq!(m.selected, 1);
        m.step(1, 0);
        let per = m.layout().per_col;
        assert_eq!(m.selected, 1 + per);
        m.step(0, 100);
        assert_eq!(m.pick(m.selected), Some(Pick::Stop));
        m.step(0, -100);
        assert_eq!(m.selected, 0);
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
