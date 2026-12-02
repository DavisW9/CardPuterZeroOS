//! `gh0st_run`: the loop, its arguments and its signals.

use crate::page::{CPage, VTable};
use gh0st_app::{Options, embed};
use std::ffi::{CStr, OsString, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ERR_MAJOR: c_int = -1;
pub const ERR_ARG: c_int = -2;
pub const ERR_BUSY: c_int = -3;

/// An app runs: one per process.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The signals the loop takes over, given back when it ends: a Python
/// caller wants its Ctrl+C again.
const SIGNALS: [c_int; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGCHLD];

#[unsafe(no_mangle)]
pub extern "C" fn gh0st_sdk_major() -> u32 {
    gh0st_app::SDK
}

/// # Safety
/// `vt` points at a `gh0st_page_vtable` of the size it says; a non-null
/// `argv` holds `argc` NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_run_v(
    major: u32,
    vt: *const VTable,
    user: *mut c_void,
    argc: c_int,
    argv: *const *const c_char,
) -> c_int {
    if major != gh0st_app::SDK {
        return ERR_MAJOR;
    }
    // SAFETY: the size alone, as the caller promises a vtable.
    if vt.is_null() || unsafe { vt.cast::<usize>().read_unaligned() } < size_of::<usize>() {
        return ERR_ARG;
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return ERR_BUSY;
    }
    // SAFETY: checked above; the page owns `user` from here.
    let Some(page) = (unsafe { CPage::new(vt, user) }) else {
        RUNNING.store(false, Ordering::SeqCst);
        return ERR_ARG;
    };
    // SAFETY: the caller's argv.
    let args = unsafe { args(argc, argv) };
    let saved = save_signals();
    let code = embed::run(Box::new(page), Options::default(), &args);
    restore_signals(&saved);
    RUNNING.store(false, Ordering::SeqCst);
    code
}

/// The arguments after the program's name, or the process's own.
///
/// # Safety
/// A non-null `argv` holds `argc` NUL-terminated strings or NULLs.
unsafe fn args(argc: c_int, argv: *const *const c_char) -> Vec<OsString> {
    if argv.is_null() {
        return std::env::args_os().skip(1).collect();
    }
    (1..argc.max(0) as usize)
        .filter_map(|i| {
            // SAFETY: inside the caller's array.
            let p = unsafe { *argv.add(i) };
            // SAFETY: a NUL-terminated string, by the caller's promise.
            (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) })
        })
        .map(|s| std::ffi::OsStr::from_bytes(s.to_bytes()).to_owned())
        .collect()
}

fn save_signals() -> Vec<(c_int, libc::sigaction)> {
    SIGNALS
        .iter()
        .filter_map(|&s| {
            // SAFETY: a zeroed sigaction for the kernel to fill.
            let mut old: libc::sigaction = unsafe { std::mem::zeroed() };
            // SAFETY: reading the current action only.
            (unsafe { libc::sigaction(s, std::ptr::null(), &mut old) } == 0).then_some((s, old))
        })
        .collect()
}

fn restore_signals(saved: &[(c_int, libc::sigaction)]) {
    for (s, old) in saved {
        // SAFETY: putting back what the kernel gave us.
        unsafe { libc::sigaction(*s, old, std::ptr::null_mut()) };
    }
}

/// Ends the running app as SIGTERM does. Nothing when none runs, where
/// SIGTERM would kill the process.
#[unsafe(no_mangle)]
pub extern "C" fn gh0st_quit() {
    if RUNNING.load(Ordering::SeqCst) {
        // SAFETY: the loop's handler takes it and the loop quits.
        unsafe { libc::raise(libc::SIGTERM) };
    }
}
