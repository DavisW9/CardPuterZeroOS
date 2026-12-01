//! `gh0st_bars` and `gh0st_commands`: what a page shows on its bars and
//! lists in its menu, built from C one call at a time.

use crate::abi::Str;
use gh0st_app::embed;
use gh0st_app::{Bars, Chip, Command, Commands};
use std::collections::BTreeSet;
use std::sync::Mutex;

/// Each distinct string once, for the life of the process: `Command`
/// keeps `&'static str` for keys, groups, modes and chips, which a C app
/// draws from a fixed set.
fn intern(s: &str) -> &'static str {
    static SET: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    // One thread only; a poisoned lock still holds a good set.
    let mut set = SET.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&k) = set.get(s) {
        return k;
    }
    let k: &'static str = Box::leak(s.into());
    set.insert(k);
    k
}

#[derive(Default)]
pub struct BarsH {
    kind: u32,
    over: bool,
    no_menu: bool,
    chips: [Option<Chip>; 4],
    hints: Vec<(String, String)>,
}

impl BarsH {
    pub fn build(self) -> Bars {
        let mut b = match self.kind {
            1 => Bars::top_only(),
            2 => Bars::actions(),
            3 => Bars::none(),
            4 => Bars::full(),
            _ => Bars::top(),
        };
        if self.over {
            b = b.over();
        }
        if self.no_menu {
            b = b.no_menu();
        }
        for (i, c) in self.chips.into_iter().enumerate() {
            if let Some(c) = c {
                b = b.chip(i as u8 + 4, c);
            }
        }
        if !self.hints.is_empty() {
            b = b.hints(self.hints.iter().map(|(k, l)| (k.as_str(), l.as_str())));
        }
        b
    }
}

/// # Safety
/// `b` is the handle given to the `bars` hook running now.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_bars_set(b: *mut BarsH, kind: u32) {
    // SAFETY: the hook's handle.
    if let Some(b) = unsafe { b.as_mut() } {
        b.kind = kind;
    }
}

/// # Safety
/// As `gh0st_bars_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_bars_over(b: *mut BarsH) {
    // SAFETY: the hook's handle.
    if let Some(b) = unsafe { b.as_mut() } {
        b.over = true;
    }
}

/// # Safety
/// As `gh0st_bars_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_bars_no_menu(b: *mut BarsH) {
    // SAFETY: the hook's handle.
    if let Some(b) = unsafe { b.as_mut() } {
        b.no_menu = true;
    }
}

const DANGER: u32 = 1;
const HOLD: u32 = 2;
const ARMED: u32 = 4;
const MAIN: u32 = 8;
const ON: u32 = 16;
const DISABLED: u32 = 32;
const BUSY: u32 = 64;

fn chip(icon: &str, word: &str, flags: u32) -> Chip {
    let mut c = Chip::new(icon, word);
    if flags & DANGER != 0 {
        c = c.danger();
    }
    if flags & HOLD != 0 {
        c = c.hold();
    }
    if flags & MAIN != 0 {
        c = c.main();
    }
    c.armed(flags & ARMED != 0)
        .on(flags & ON != 0)
        .disabled(flags & DISABLED != 0)
        .busy(flags & BUSY != 0)
}

fn put_chip(b: *mut BarsH, key: u8, icon: Str, word: Str, flags: u32, id: Option<u32>) {
    // SAFETY: the hook's handle, by the exported call's contract.
    let Some(b) = (unsafe { b.as_mut() }) else {
        return;
    };
    let Some(slot) = key.checked_sub(4).and_then(|i| b.chips.get_mut(i as usize)) else {
        return;
    };
    // SAFETY: the app's strings.
    let mut c = chip(&unsafe { icon.text() }, &unsafe { word.text() }, flags);
    if let Some(id) = id {
        c = c.runs(id);
    }
    *slot = Some(c);
}

/// # Safety
/// As `gh0st_bars_set`; strings as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_bars_chip(b: *mut BarsH, key: u8, icon: Str, word: Str, flags: u32) {
    put_chip(b, key, icon, word, flags, None);
}

/// # Safety
/// As `gh0st_bars_set`; strings as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_bars_chip_runs(
    b: *mut BarsH,
    key: u8,
    icon: Str,
    word: Str,
    id: u32,
    flags: u32,
) {
    put_chip(b, key, icon, word, flags, Some(id));
}

/// # Safety
/// As `gh0st_bars_set`; strings as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_bars_hint(b: *mut BarsH, key: Str, label: Str) {
    // SAFETY: the hook's handle and the app's strings.
    if let Some(b) = unsafe { b.as_mut() } {
        let (k, l) = unsafe { (key.text(), label.text()) };
        b.hints.push((k.into_owned(), l.into_owned()));
    }
}

/// The commands hook's handle: the list, and the command the calls after
/// an add shape until the next add.
pub struct CommandsH {
    c: *mut Commands,
    pending: Option<Command>,
}

impl CommandsH {
    pub fn new(c: &mut Commands) -> CommandsH {
        CommandsH { c, pending: None }
    }

    fn flush(&mut self) {
        if let Some(cmd) = self.pending.take() {
            // SAFETY: the list outlives the hook, and the handle with it.
            if let Some(c) = unsafe { self.c.as_mut() } {
                c.add(cmd);
            }
        }
    }

    pub fn finish(mut self) {
        self.flush();
    }

    fn start(&mut self, cmd: Command) {
        self.flush();
        self.pending = Some(cmd);
    }

    fn shape(&mut self, f: impl FnOnce(Command) -> Command) {
        self.pending = self.pending.take().map(f);
    }
}

/// The handle under a pointer.
///
/// # Safety
/// `c` is NULL or the handle given to the `commands` hook running now.
unsafe fn handle<'a>(c: *mut CommandsH) -> Option<&'a mut CommandsH> {
    // SAFETY: the caller's promise.
    unsafe { c.as_mut() }
}

/// # Safety
/// `c` is the hook's handle; `name` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_group(c: *mut CommandsH, name: Str) {
    // SAFETY: the hook's handle and the app's string.
    if let Some(h) = unsafe { handle(c) } {
        h.flush();
        let name = intern(&unsafe { name.text() });
        // SAFETY: the list outlives the hook.
        if let Some(list) = unsafe { h.c.as_mut() } {
            list.group(name);
        }
    }
}

/// # Safety
/// `c` is the hook's handle; `label` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_action(c: *mut CommandsH, id: u32, label: Str) {
    // SAFETY: the hook's handle and the app's string.
    if let Some(h) = unsafe { handle(c) } {
        h.start(Command::action(id, unsafe { label.text() }.into_owned()));
    }
}

/// # Safety
/// `c` is the hook's handle; `label` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_toggle(c: *mut CommandsH, id: u32, label: Str, on: bool) {
    // SAFETY: the hook's handle and the app's string.
    if let Some(h) = unsafe { handle(c) } {
        h.start(Command::toggle(
            id,
            unsafe { label.text() }.into_owned(),
            on,
        ));
    }
}

/// # Safety
/// `c` is the hook's handle; strings as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_choice(c: *mut CommandsH, id: u32, label: Str, value: Str) {
    // SAFETY: the hook's handle and the app's strings.
    if let Some(h) = unsafe { handle(c) } {
        let (l, v) = unsafe { (label.text().into_owned(), value.text().into_owned()) };
        h.start(Command::choice(id, l, v));
    }
}

/// # Safety
/// `c` is the hook's handle; `spec` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_keys(c: *mut CommandsH, spec: Str) -> bool {
    // SAFETY: the app's string.
    let spec = unsafe { spec.text() };
    // A word that names no key would assert in a debug build.
    if !embed::keys_ok(&spec) {
        return false;
    }
    // SAFETY: the hook's handle.
    let Some(h) = (unsafe { handle(c) }) else {
        return false;
    };
    let spec = intern(&spec);
    h.shape(|cmd| cmd.keys(spec));
    true
}

/// # Safety
/// `c` is the hook's handle; strings as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_chip(c: *mut CommandsH, key: u8, icon: Str, word: Str) {
    if !(5..=7).contains(&key) {
        return;
    }
    // SAFETY: the hook's handle and the app's strings.
    if let Some(h) = unsafe { handle(c) } {
        let (i, w) = unsafe { (intern(&icon.text()), intern(&word.text())) };
        h.shape(|cmd| cmd.chip(key, i, w));
    }
}

/// # Safety
/// `c` is the hook's handle; `word` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_hint(c: *mut CommandsH, word: Str) {
    // SAFETY: the hook's handle and the app's string.
    if let Some(h) = unsafe { handle(c) } {
        let w = intern(&unsafe { word.text() });
        h.shape(|cmd| cmd.hint(w));
    }
}

/// # Safety
/// `c` is the hook's handle; `name` as `gh0st_str`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_mode(c: *mut CommandsH, name: Str, on: bool) {
    // SAFETY: the hook's handle and the app's string.
    if let Some(h) = unsafe { handle(c) } {
        let n = intern(&unsafe { name.text() });
        h.shape(|cmd| cmd.mode(n, on));
    }
}

macro_rules! shape {
    ($name:ident, |$cmd:ident| $body:expr) => {
        /// # Safety
        /// `c` is the hook's handle.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(c: *mut CommandsH) {
            // SAFETY: the hook's handle.
            if let Some(h) = unsafe { handle(c) } {
                h.shape(|$cmd| $body);
            }
        }
    };
}

shape!(gh0st_commands_keys_only, |cmd| cmd.keys_only());
shape!(gh0st_commands_repeats, |cmd| cmd.repeats());
shape!(gh0st_commands_confirm, |cmd| cmd.confirm());
shape!(gh0st_commands_closes, |cmd| cmd.closes());
shape!(gh0st_commands_opens, |cmd| cmd.opens());

/// # Safety
/// `c` is the hook's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_commands_enabled(c: *mut CommandsH, on: bool) {
    // SAFETY: the hook's handle.
    if let Some(h) = unsafe { handle(c) } {
        h.shape(|cmd| cmd.enabled(on));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_is_kept_once() {
        let a = intern(&String::from("Ctrl+s"));
        let b = intern(&String::from("Ctrl+s"));
        assert!(std::ptr::eq(a, b));
    }
}
