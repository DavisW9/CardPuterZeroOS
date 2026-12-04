//! The state a page keeps for its widgets, owned by the app: a list's and
//! a grid's selection, a text field, a scroll.

use crate::abi::{self, KeyC, Str};
use gh0st_app::{Action, Edit, Grid, List, Scroll, TextField};

pub struct ListH(pub List);
pub struct GridH(pub Grid);
pub struct FieldH(pub TextField);
pub struct ScrollH(pub Scroll);

/// Frees what a `_new` call made.
///
/// # Safety
/// `p` is NULL or came from `Box::into_raw` and is freed once.
unsafe fn free<T>(p: *mut T) {
    if !p.is_null() {
        // SAFETY: the caller's promise.
        drop(unsafe { Box::from_raw(p) });
    }
}

/// `gh0st_action`.
#[repr(C)]
pub struct ActionC {
    pub kind: u32,
    pub index: usize,
    pub delta: i32,
}

#[unsafe(no_mangle)]
pub extern "C" fn gh0st_list_new(stopping: bool) -> *mut ListH {
    let l = if stopping {
        List::stopping()
    } else {
        List::new()
    };
    Box::into_raw(Box::new(ListH(l)))
}

/// # Safety
/// `l` from `gh0st_list_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_list_free(l: *mut ListH) {
    // SAFETY: the caller's promise.
    unsafe { free(l) }
}

/// # Safety
/// `l` from `gh0st_list_new`; `key` a `gh0st_key`; a non-null `out`
/// takes the action.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_list_key(
    l: *mut ListH,
    key: *const KeyC,
    out: *mut ActionC,
) -> bool {
    // SAFETY: the app's list and key.
    let (Some(l), Some(k)) = (unsafe { l.as_mut() }, unsafe { abi::key_in(key) }) else {
        return false;
    };
    let a = match l.0.key(k) {
        Some(Action::Open(i)) => ActionC {
            kind: 1,
            index: i,
            delta: 0,
        },
        Some(Action::Change(i, d)) => ActionC {
            kind: 2,
            index: i,
            delta: d,
        },
        Some(_) => ActionC {
            kind: 0,
            index: 0,
            delta: 0,
        },
        None => return false,
    };
    // SAFETY: the caller's out pointer.
    if let Some(out) = unsafe { out.as_mut() } {
        *out = a;
    }
    true
}

/// # Safety
/// `l` from `gh0st_list_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_list_selected(l: *const ListH) -> usize {
    // SAFETY: the app's list.
    unsafe { l.as_ref() }.map_or(0, |l| l.0.selected())
}

/// # Safety
/// `l` from `gh0st_list_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_list_select(l: *mut ListH, i: usize) {
    // SAFETY: the app's list.
    if let Some(l) = unsafe { l.as_mut() } {
        l.0.select(i);
    }
}

/// # Safety
/// `l` from `gh0st_list_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_list_set_len(l: *mut ListH, n: usize) {
    // SAFETY: the app's list.
    if let Some(l) = unsafe { l.as_mut() } {
        l.0.set_len(n);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn gh0st_grid_new() -> *mut GridH {
    Box::into_raw(Box::new(GridH(Grid::new())))
}

/// # Safety
/// `g` from `gh0st_grid_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_grid_free(g: *mut GridH) {
    // SAFETY: the caller's promise.
    unsafe { free(g) }
}

/// # Safety
/// `g` from `gh0st_grid_new`; `key` a `gh0st_key`; a non-null `opened`
/// takes the tile.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_grid_key(
    g: *mut GridH,
    key: *const KeyC,
    opened: *mut usize,
) -> bool {
    // SAFETY: the app's grid and key.
    let (Some(g), Some(k)) = (unsafe { g.as_mut() }, unsafe { abi::key_in(key) }) else {
        return false;
    };
    let Some(i) = g.0.key(k) else {
        return false;
    };
    // SAFETY: the caller's out pointer.
    if let Some(out) = unsafe { opened.as_mut() } {
        *out = i;
    }
    true
}

/// # Safety
/// `g` from `gh0st_grid_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_grid_selected(g: *const GridH) -> usize {
    // SAFETY: the app's grid.
    unsafe { g.as_ref() }.map_or(0, |g| g.0.selected())
}

/// # Safety
/// `g` from `gh0st_grid_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_grid_select(g: *mut GridH, i: usize) {
    // SAFETY: the app's grid.
    if let Some(g) = unsafe { g.as_mut() } {
        g.0.select(i);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn gh0st_field_new(masked: bool) -> *mut FieldH {
    let f = if masked {
        TextField::masked()
    } else {
        TextField::new()
    };
    Box::into_raw(Box::new(FieldH(f)))
}

/// # Safety
/// `f` from `gh0st_field_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_field_free(f: *mut FieldH) {
    // SAFETY: the caller's promise.
    unsafe { free(f) }
}

/// # Safety
/// `f` from `gh0st_field_new`; `key` a `gh0st_key`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_field_key(f: *mut FieldH, key: *const KeyC) -> u32 {
    // SAFETY: the app's field and key.
    let (Some(f), Some(k)) = (unsafe { f.as_mut() }, unsafe { abi::key_in(key) }) else {
        return 0;
    };
    match f.0.key(k) {
        None => 0,
        Some(Edit::Changed) => 1,
        Some(Edit::Submit) => 2,
        Some(_) => 3,
    }
}

/// # Safety
/// `f` from `gh0st_field_new`. The text lives until the field changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_field_text(f: *const FieldH) -> Str {
    // SAFETY: the app's field.
    unsafe { f.as_ref() }.map_or_else(Str::default, |f| Str::of(f.0.text().as_bytes()))
}

/// # Safety
/// `f` from `gh0st_field_new`; `s` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_field_set(f: *mut FieldH, s: Str) {
    // SAFETY: the app's field and string.
    if let Some(f) = unsafe { f.as_mut() } {
        f.0.set(&unsafe { s.text() });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn gh0st_scroll_new() -> *mut ScrollH {
    Box::into_raw(Box::new(ScrollH(Scroll::new())))
}

/// # Safety
/// `s` from `gh0st_scroll_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_scroll_free(s: *mut ScrollH) {
    // SAFETY: the caller's promise.
    unsafe { free(s) }
}

/// # Safety
/// `s` from `gh0st_scroll_new`; `key` a `gh0st_key`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_scroll_key(s: *mut ScrollH, key: *const KeyC) -> bool {
    // SAFETY: the app's scroll and key.
    match (unsafe { s.as_mut() }, unsafe { abi::key_in(key) }) {
        (Some(s), Some(k)) => s.0.key(k),
        _ => false,
    }
}

/// # Safety
/// `s` from `gh0st_scroll_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_scroll_reset(s: *mut ScrollH) {
    // SAFETY: the app's scroll.
    if let Some(s) = unsafe { s.as_mut() } {
        s.0.reset();
    }
}
