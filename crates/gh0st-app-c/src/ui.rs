//! `gh0st_ui`: drawing, during the `draw` hook.

use crate::abi::{self, RectC, Str, versioned_slice};
use crate::widgets::{FieldH, GridH, ListH, ScrollH};
use gh0st_app::gfx::widgets::{AppItem, Visual};
use gh0st_app::gfx::{Color, Font, Theme};
use gh0st_app::{KeyHint, Row, Target, Ui};
use std::borrow::Cow;

/// A `Ui` as C sees it: never built, only pointed at.
pub struct UiH {
    _opaque: [u8; 0],
}

impl UiH {
    pub fn of(ui: &mut Ui) -> *mut UiH {
        (ui as *mut Ui<'_>).cast()
    }
}

/// The Ui under a handle.
///
/// # Safety
/// `h` is NULL or the handle given to the `draw` hook running now.
unsafe fn ui<'a>(h: *mut UiH) -> Option<&'a mut Ui<'a>> {
    // SAFETY: the caller's promise: a live Ui for the hook's length.
    unsafe { h.cast::<Ui<'a>>().as_mut() }
}

/// # Safety
/// As [`ui`], read only.
unsafe fn ui_ref<'a>(h: *const UiH) -> Option<&'a Ui<'a>> {
    // SAFETY: as above.
    unsafe { h.cast::<Ui<'a>>().as_ref() }
}

macro_rules! text_call {
    ($name:ident, $method:ident) => {
        /// # Safety
        /// `h` is the draw hook's handle; `s` as `gh0st_str`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(h: *mut UiH, s: Str) {
            // SAFETY: the hook's handle and the app's string.
            if let Some(ui) = unsafe { ui(h) } {
                ui.$method(&unsafe { s.text() });
            }
        }
    };
}

text_call!(gh0st_ui_heading, heading);
text_call!(gh0st_ui_text, text);
text_call!(gh0st_ui_note, note);
text_call!(gh0st_ui_section, section);
text_call!(gh0st_ui_big, big);

/// # Safety
/// `h` is the draw hook's handle; strings as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_readout(h: *mut UiH, label: Str, value: Str) {
    // SAFETY: the hook's handle and the app's strings.
    if let Some(ui) = unsafe { ui(h) } {
        ui.readout(&unsafe { label.text() }, &unsafe { value.text() });
    }
}

/// # Safety
/// `h` is the draw hook's handle; strings as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_message(h: *mut UiH, icon: Str, s: Str) {
    // SAFETY: the hook's handle and the app's strings.
    if let Some(ui) = unsafe { ui(h) } {
        ui.message(&unsafe { icon.text() }, &unsafe { s.text() });
    }
}

/// # Safety
/// `h` is the draw hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_space(h: *mut UiH, px: i32) {
    // SAFETY: the hook's handle.
    if let Some(ui) = unsafe { ui(h) } {
        ui.space(px.clamp(0, 4096));
    }
}

/// # Safety
/// `h` is the draw hook's handle; `label` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_progress(h: *mut UiH, label: Str, percent: i32, phase: u8) {
    // SAFETY: the hook's handle and the app's string.
    if let Some(ui) = unsafe { ui(h) } {
        let value = (percent >= 0).then(|| percent.min(100) as u8);
        ui.progress(&unsafe { label.text() }, value, phase);
    }
}

/// `gh0st_key_hint`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct KeyHintC {
    pub size: usize,
    pub key: Str,
    pub label: Str,
    pub runs: u8,
    pub command: u32,
}

/// The hints a C array names, their strings copied.
///
/// # Safety
/// A non-null `keys` points at `n` `gh0st_key_hint`s.
unsafe fn hints(keys: *const KeyHintC, n: usize) -> Vec<(String, String, Option<u32>)> {
    // SAFETY: passed on.
    unsafe { versioned_slice(keys, n) }
        .into_iter()
        .map(|k| {
            // SAFETY: the app's strings.
            let (key, label) = unsafe { (k.key.text(), k.label.text()) };
            (
                key.into_owned(),
                label.into_owned(),
                (k.runs != 0).then_some(k.command),
            )
        })
        .collect()
}

/// # Safety
/// `h` is the draw hook's handle; `keys` points at `n` hints.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_keys(h: *mut UiH, keys: *const KeyHintC, n: usize) {
    // SAFETY: the app's array.
    let owned = unsafe { hints(keys, n) };
    let hints: Vec<KeyHint> = owned
        .iter()
        .map(|(k, l, c)| {
            let h = KeyHint::new(k, l);
            match c {
                Some(id) => h.runs(*id),
                None => h,
            }
        })
        .collect();
    // SAFETY: the hook's handle.
    if let Some(ui) = unsafe { ui(h) } {
        ui.keys(&hints);
    }
}

/// # Safety
/// `h` is the draw hook's handle; strings as `gh0st_str`; `keys` points
/// at `n` hints.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_notice(
    h: *mut UiH,
    icon: Str,
    tone: i32,
    text: Str,
    note: Str,
    keys: *const KeyHintC,
    n: usize,
) {
    // SAFETY: the app's array and strings.
    let owned = unsafe { hints(keys, n) };
    let pairs: Vec<(&str, &str)> = owned.iter().map(|(k, l, _)| (&**k, &**l)).collect();
    let tone = (tone >= 0).then(|| abi::tone_in(tone as u32));
    // SAFETY: the hook's handle and the app's strings.
    if let Some(ui) = unsafe { ui(h) } {
        let (i, t, no) = unsafe { (icon.text(), text.text(), note.text()) };
        ui.notice(&i, tone, &t, &no, &pairs);
    }
}

/// `gh0st_row`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RowC {
    pub size: usize,
    pub kind: u32,
    pub flags: u32,
    pub label: Str,
    pub value: Str,
    pub icon: Str,
    pub note: Str,
    pub disabled: Str,
    pub tone: u32,
    pub level: u32,
}

const ON: u32 = 1;
const DIM: u32 = 2;
const PLAIN: u32 = 4;
const BLANK: u32 = 8;
const DANGER: u32 = 16;
const ARMED: u32 = 32;
const MARKED: u32 = 64;

/// A row's strings, copied out of C so the rows can borrow them.
struct RowText<'a> {
    c: RowC,
    label: Cow<'a, str>,
    value: Cow<'a, str>,
    icon: Cow<'a, str>,
    note: Cow<'a, str>,
    disabled: Cow<'a, str>,
}

impl RowText<'_> {
    fn row(&self) -> Row<'_> {
        let on = self.c.flags & ON != 0;
        let level = self.c.level.min(100) as u8;
        let mut r = match self.c.kind {
            1 => Row::link(&self.label),
            2 => Row::info(&self.label, &self.value),
            3 => Row::toggle(&self.label, on),
            4 => Row::choice(&self.label, &self.value),
            5 => Row::level(&self.label, level),
            6 => Row::pick(&self.label, on),
            7 => Row::tag(&self.label, &self.value, abi::tone_in(self.c.tone)),
            8 => Row::signal(&self.label, level, on),
            _ => Row::text(&self.label),
        };
        if self.c.kind == 1 && !self.value.is_empty() {
            r = r.value(&self.value);
        }
        if !self.icon.is_empty() {
            r = r.icon(&self.icon);
        }
        if !self.note.is_empty() {
            r = r.note(&self.note);
        }
        if !self.disabled.is_empty() {
            r = r.disabled(&self.disabled);
        }
        let f = self.c.flags;
        if f & DIM != 0 {
            r = r.dim();
        }
        if f & PLAIN != 0 {
            r = r.plain();
        }
        if f & BLANK != 0 {
            r = r.blank();
        }
        if f & DANGER != 0 {
            r = r.danger();
        }
        r.armed(f & ARMED != 0).marked(f & MARKED != 0)
    }
}

/// # Safety
/// `h` is the draw hook's handle; `list` one from `gh0st_list_new`; `rows`
/// points at `n` rows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_list(
    h: *mut UiH,
    list: *const ListH,
    rows: *const RowC,
    n: usize,
) {
    // SAFETY: the app's list.
    let Some(list) = (unsafe { list.as_ref() }) else {
        return;
    };
    // SAFETY: the app's array and its strings.
    let texts: Vec<RowText> = unsafe { versioned_slice(rows, n) }
        .into_iter()
        .map(|c| unsafe {
            RowText {
                label: c.label.text(),
                value: c.value.text(),
                icon: c.icon.text(),
                note: c.note.text(),
                disabled: c.disabled.text(),
                c,
            }
        })
        .collect();
    let rows: Vec<Row> = texts.iter().map(RowText::row).collect();
    // SAFETY: the hook's handle.
    if let Some(ui) = unsafe { ui(h) } {
        ui.list(&list.0, &rows);
    }
}

/// `gh0st_item`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ItemC {
    pub size: usize,
    pub label: Str,
    pub note: Str,
    pub icon: Str,
    pub letter: u32,
    pub tint: u32,
    pub count: u32,
    pub tag: Str,
    pub tag_tone: u32,
}

struct ItemText<'a> {
    c: ItemC,
    label: Cow<'a, str>,
    note: Cow<'a, str>,
    icon: Cow<'a, str>,
    tag: Cow<'a, str>,
}

impl ItemText<'_> {
    fn item(&self, t: &Theme) -> AppItem<'_> {
        let tint = t.c.tints[self.c.tint as usize % t.c.tints.len()];
        let visual = if self.icon.is_empty() {
            let ch = char::from_u32(self.c.letter)
                .filter(|_| self.c.letter != 0)
                .or_else(|| self.label.chars().next())
                .unwrap_or(' ');
            Visual::Letter { ch, tint }
        } else {
            Visual::Badge {
                icon: &self.icon,
                tint,
            }
        };
        AppItem {
            label: &self.label,
            note: &self.note,
            visual,
            pinned: false,
            count: self.c.count,
            tag: (!self.tag.is_empty()).then(|| (&*self.tag, abi::tone_in(self.c.tag_tone))),
        }
    }
}

/// # Safety
/// A non-null `items` points at `n` `gh0st_item`s.
unsafe fn items<'a>(items: *const ItemC, n: usize) -> Vec<ItemText<'a>> {
    // SAFETY: the app's array and its strings.
    unsafe { versioned_slice(items, n) }
        .into_iter()
        .map(|c| unsafe {
            ItemText {
                label: c.label.text(),
                note: c.note.text(),
                icon: c.icon.text(),
                tag: c.tag.text(),
                c,
            }
        })
        .collect()
}

/// # Safety
/// `h` is the draw hook's handle; `list` from `gh0st_list_new`; `it`
/// points at `n` items.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_apps(
    h: *mut UiH,
    list: *const ListH,
    it: *const ItemC,
    n: usize,
) {
    // SAFETY: the hook's handle, the app's list and array.
    let (Some(ui), Some(list)) = (unsafe { ui(h) }, unsafe { list.as_ref() }) else {
        return;
    };
    let texts = unsafe { items(it, n) };
    let t = *ui.theme();
    let all: Vec<AppItem> = texts.iter().map(|i| i.item(&t)).collect();
    ui.apps(&list.0, &all);
}

/// # Safety
/// `h` is the draw hook's handle; `grid` from `gh0st_grid_new`; `it`
/// points at `n` items.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_tiles(
    h: *mut UiH,
    grid: *const GridH,
    it: *const ItemC,
    n: usize,
) {
    // SAFETY: the hook's handle, the app's grid and array.
    let (Some(ui), Some(grid)) = (unsafe { ui(h) }, unsafe { grid.as_ref() }) else {
        return;
    };
    let texts = unsafe { items(it, n) };
    let t = *ui.theme();
    let all: Vec<AppItem> = texts.iter().map(|i| i.item(&t)).collect();
    ui.tiles(&grid.0, &all);
}

/// # Safety
/// `h` is the draw hook's handle; `field` from `gh0st_field_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_field(
    h: *mut UiH,
    field: *const FieldH,
    placeholder: Str,
    focused: bool,
) {
    // SAFETY: the hook's handle, the app's field and string.
    if let (Some(ui), Some(f)) = (unsafe { ui(h) }, unsafe { field.as_ref() }) {
        ui.field(&f.0, &unsafe { placeholder.text() }, focused);
    }
}

/// # Safety
/// `h` is the draw hook's handle; `scroll` from `gh0st_scroll_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_scroll_text(h: *mut UiH, scroll: *const ScrollH, s: Str) {
    // SAFETY: the hook's handle, the app's scroll and string.
    if let (Some(ui), Some(sc)) = (unsafe { ui(h) }, unsafe { scroll.as_ref() }) {
        ui.scroll_text(&sc.0, &unsafe { s.text() });
    }
}

/// # Safety
/// `h` is the draw hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_area(h: *const UiH) -> RectC {
    // SAFETY: the hook's handle.
    unsafe { ui_ref(h) }.map_or_else(RectC::default, |ui| ui.area().into())
}

/// # Safety
/// `h` is the draw hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_take(h: *mut UiH, rows: i32) -> RectC {
    // SAFETY: the hook's handle.
    unsafe { ui(h) }.map_or_else(RectC::default, |ui| ui.take(rows.clamp(0, 4096)).into())
}

fn color(t: &Theme, role: u32) -> Color {
    let c = &t.c;
    match role {
        0 => c.bg,
        1 => c.surface,
        2 => c.fg,
        3 => c.muted,
        4 => c.accent,
        5 => c.accent_fg,
        6 => c.border,
        7 => c.info,
        8 => c.ok,
        9 => c.warning,
        10 => c.critical,
        11 => c.soft(),
        12 => c.disabled(),
        16..=21 => c.tints[(role - 16) as usize],
        _ => c.fg,
    }
}

fn face(t: &Theme, face: u32) -> Font {
    let f = &t.f;
    match face {
        0 => f.small,
        1 => f.small_bold,
        3 => f.body_bold,
        4 => f.title,
        5 => f.big,
        6 => f.mono,
        7 => f.mono_bold,
        _ => f.body,
    }
}

/// # Safety
/// `h` is the draw hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_color(h: *const UiH, role: u32) -> u16 {
    // SAFETY: the hook's handle.
    unsafe { ui_ref(h) }.map_or(0, |ui| color(ui.theme(), role))
}

/// # Safety
/// `h` is the draw hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_fill(h: *mut UiH, r: RectC, c: u16) {
    // SAFETY: the hook's handle.
    if let Some(ui) = unsafe { ui(h) } {
        ui.canvas().fill(r.into(), c);
    }
}

/// # Safety
/// `h` is the draw hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_round_rect(h: *mut UiH, r: RectC, radius: i32, c: u16) {
    // SAFETY: the hook's handle.
    if let Some(ui) = unsafe { ui(h) } {
        let r: gh0st_app::gfx::Rect = r.into();
        ui.canvas()
            .round_rect(r, radius.clamp(0, r.w.min(r.h) / 2), c);
    }
}

/// # Safety
/// `h` is the draw hook's handle; `s` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_draw_text(
    h: *mut UiH,
    f: u32,
    x: i32,
    baseline: i32,
    s: Str,
    c: u16,
) -> i32 {
    // SAFETY: the hook's handle.
    let Some(ui) = (unsafe { ui(h) }) else {
        return x;
    };
    let font = face(ui.theme(), f);
    let (x, baseline) = (abi::coord(x), abi::coord(baseline));
    // SAFETY: the app's string.
    font.draw(ui.canvas(), x, baseline, &unsafe { s.text() }, c)
}

/// # Safety
/// `h` is the draw hook's handle; `s` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_measure(h: *const UiH, f: u32, s: Str) -> i32 {
    // SAFETY: the hook's handle and the app's string.
    unsafe { ui_ref(h) }.map_or(0, |ui| face(ui.theme(), f).measure(&unsafe { s.text() }))
}

/// # Safety
/// `h` is the draw hook's handle; a non-null `px` points at
/// `stride * (h - 1) + w` pixels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_blit565(
    h: *mut UiH,
    x: i32,
    y: i32,
    w: i32,
    rows: i32,
    stride: usize,
    px: *const u16,
) {
    let (x, y) = (abi::coord(x), abi::coord(y));
    let (w, rows) = (w.min(1 << 15), rows.min(1 << 15));
    if px.is_null() || w <= 0 || rows <= 0 || stride < w as usize {
        return;
    }
    let Some(len) = stride
        .checked_mul(rows as usize - 1)
        .and_then(|n| n.checked_add(w as usize))
        .filter(|&n| n <= isize::MAX as usize / 2)
    else {
        return;
    };
    // SAFETY: the caller's pixels, the length in range.
    let src = unsafe { std::slice::from_raw_parts(px, len) };
    // SAFETY: the hook's handle.
    if let Some(ui) = unsafe { ui(h) } {
        ui.canvas().blit565(x, y, w, rows, stride, src);
    }
}

/// # Safety
/// `h` is the draw hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_ui_hit(h: *mut UiH, r: RectC, id: u32) {
    // SAFETY: the hook's handle.
    if let Some(ui) = unsafe { ui(h) } {
        ui.hit(r.into(), Target::Raw(id));
    }
}
