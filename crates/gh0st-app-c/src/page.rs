//! A page whose hooks are C functions: `gh0st_page_vtable` as a
//! `gh0st_app::Page`.

use crate::abi::{self, KeyC, PointerC, StepC, Str, versioned};
use crate::bars::{BarsH, CommandsH};
use crate::cx::CxH;
use crate::ui::UiH;
use gh0st_app::embed;
use gh0st_app::{Answer, Bars, Commands, Cx, Job, JobEvent, Key, Page, Pointer, Step, Timer, Tone};
use gh0st_app::{Ui, Watch};
use std::cell::RefCell;
use std::ffi::c_void;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

type User = *mut c_void;
type TextHook = Option<unsafe extern "C" fn(User, *mut Text)>;
type CxHook = Option<unsafe extern "C" fn(User, *mut CxH)>;

/// `gh0st_page_vtable`. Bools that C returns are read as bytes. Hooks
/// only ever go on the end.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VTable {
    pub size: usize,
    pub destroy: Option<unsafe extern "C" fn(User)>,
    pub title: TextHook,
    pub draw: Option<unsafe extern "C" fn(User, *mut UiH)>,
    pub icon: TextHook,
    pub context: TextHook,
    pub about: TextHook,
    pub status: Option<unsafe extern "C" fn(User, *mut Text, *mut u32)>,
    pub bars: Option<unsafe extern "C" fn(User, *mut BarsH)>,
    pub commands: Option<unsafe extern "C" fn(User, *mut CommandsH)>,
    pub typing: Option<unsafe extern "C" fn(User) -> u8>,
    pub start: CxHook,
    pub stop: CxHook,
    pub covered: CxHook,
    pub uncovered: CxHook,
    pub front: Option<unsafe extern "C" fn(User, *mut CxH, bool)>,
    pub key: Option<unsafe extern "C" fn(User, *mut CxH, *const KeyC)>,
    pub back: Option<unsafe extern "C" fn(User, *mut CxH) -> u8>,
    pub command: Option<unsafe extern "C" fn(User, *mut CxH, u32, *const StepC)>,
    pub answer: Option<unsafe extern "C" fn(User, *mut CxH, u32, u32, *const Str)>,
    pub timer: Option<unsafe extern "C" fn(User, *mut CxH, u64)>,
    pub job: Option<unsafe extern "C" fn(User, *mut CxH, u64, *const abi::JobEventC)>,
    pub ready: Option<unsafe extern "C" fn(User, *mut CxH, u64)>,
    pub opened: Option<unsafe extern "C" fn(User, *mut CxH, *const Str, usize)>,
    pub network_changed: CxHook,
    pub low_memory: Option<unsafe extern "C" fn(User, *mut CxH, u8)>,
    pub locked: Option<unsafe extern "C" fn(User, *mut CxH, bool)>,
    pub pointer: Option<unsafe extern "C" fn(User, *mut CxH, *const PointerC) -> u8>,
}

/// `gh0st_text`: where a hook puts the string it returns.
pub struct Text(Option<String>);

/// Fills a hook's out string.
///
/// # Safety
/// `out` is the `gh0st_text` the hook was given, or NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gh0st_text_set(out: *mut Text, s: Str) {
    // SAFETY: the caller's promise.
    if let Some(out) = unsafe { out.as_mut() } {
        // SAFETY: the app's string, read now.
        out.0 = Some(unsafe { s.text() }.into_owned());
    }
}

const TITLE: usize = 0;
const ICON: usize = 1;
const CONTEXT: usize = 2;
const ABOUT: usize = 3;
const STATUS: usize = 4;

pub struct CPage {
    vt: VTable,
    user: User,
    /// What each text hook returned, kept while `&self` borrows may hold
    /// it. Only a `&mut self` call, when no borrow can, lets the old go.
    texts: RefCell<[Vec<Box<str>>; 5]>,
}

impl CPage {
    /// A page from the app's vtable, copied. None for NULL or a vtable too
    /// short to say its size. The page owns `user` from here.
    ///
    /// # Safety
    /// A non-null `vt` points at a `gh0st_page_vtable` of at least the
    /// size it says, whose hooks are C functions that take `user`.
    pub unsafe fn new(vt: *const VTable, user: User) -> Option<CPage> {
        // SAFETY: passed on.
        let vt = unsafe { versioned(vt) }?;
        Some(CPage {
            vt,
            user,
            texts: RefCell::new(Default::default()),
        })
    }

    /// The string a text hook gives, or None if it gave none.
    fn text(&self, slot: usize, hook: TextHook) -> Option<&str> {
        let hook = hook?;
        let mut out = Text(None);
        // SAFETY: the app's hook with its own pointer.
        unsafe { hook(self.user, &mut out) };
        self.keep(slot, out.0?)
    }

    fn keep(&self, slot: usize, s: String) -> Option<&str> {
        let mut texts = self.texts.borrow_mut();
        let kept = &mut texts[slot];
        if kept.last().map(|k| &**k) != Some(s.as_str()) {
            kept.push(s.into_boxed_str());
        }
        let p: *const str = &**kept.last()?;
        drop(texts);
        // SAFETY: the boxed str lives until a `&mut self` call trims it,
        // which can't happen while the `&self` this borrows from lives.
        // Moving the Box in the Vec never moves the str.
        Some(unsafe { &*p })
    }

    /// Lets go of every kept string but the last of each hook.
    fn trim(&mut self) {
        for kept in self.texts.get_mut().iter_mut() {
            let n = kept.len().saturating_sub(1);
            kept.drain(..n);
        }
    }

    /// Calls a hook with the page's pointer and a handle on `cx`.
    fn with<R>(&mut self, cx: &mut Cx, f: impl FnOnce(User, *mut CxH) -> R) -> R {
        self.trim();
        let mut h = CxH::new(cx);
        f(self.user, &mut h)
    }

    fn cx_hook(&mut self, hook: CxHook, cx: &mut Cx) {
        if let Some(h) = hook {
            // SAFETY: the app's hook, its pointer and a live handle.
            self.with(cx, |u, c| unsafe { h(u, c) });
        }
    }
}

impl Drop for CPage {
    fn drop(&mut self) {
        if let Some(d) = self.vt.destroy {
            // SAFETY: the page is gone; the app frees its pointer, once.
            unsafe { d(self.user) };
        }
    }
}

impl Page for CPage {
    fn title(&self) -> &str {
        self.text(TITLE, self.vt.title).unwrap_or("")
    }

    fn icon(&self) -> &str {
        self.text(ICON, self.vt.icon).unwrap_or("")
    }

    fn context(&self) -> Option<&str> {
        self.text(CONTEXT, self.vt.context)
    }

    fn about(&self) -> &str {
        self.text(ABOUT, self.vt.about).unwrap_or("")
    }

    fn status(&self) -> Option<(&str, Tone)> {
        let hook = self.vt.status?;
        let mut out = Text(None);
        let mut tone = 0u32;
        // SAFETY: the app's hook, with locals to fill.
        unsafe { hook(self.user, &mut out, &mut tone) };
        let word = self.keep(STATUS, out.0.filter(|w| !w.is_empty())?)?;
        Some((word, abi::tone_in(tone)))
    }

    fn draw(&self, ui: &mut Ui) {
        if let Some(h) = self.vt.draw {
            // SAFETY: the app's hook; the handle lives through the call.
            unsafe { h(self.user, UiH::of(ui)) };
        }
    }

    fn bars(&self) -> Bars {
        let Some(h) = self.vt.bars else {
            return Bars::top();
        };
        let mut b = BarsH::default();
        // SAFETY: the app's hook and a local handle.
        unsafe { h(self.user, &mut b) };
        b.build()
    }

    fn commands(&self, c: &mut Commands) {
        if let Some(h) = self.vt.commands {
            let mut handle = CommandsH::new(c);
            // SAFETY: the app's hook and a local handle.
            unsafe { h(self.user, &mut handle) };
            handle.finish();
        }
    }

    fn typing(&self) -> bool {
        // SAFETY: the app's hook.
        self.vt.typing.is_some_and(|h| unsafe { h(self.user) } != 0)
    }

    fn start(&mut self, cx: &mut Cx) {
        self.cx_hook(self.vt.start, cx);
    }

    fn stop(&mut self, cx: &mut Cx) {
        self.cx_hook(self.vt.stop, cx);
    }

    fn covered(&mut self, cx: &mut Cx) {
        self.cx_hook(self.vt.covered, cx);
    }

    fn uncovered(&mut self, cx: &mut Cx) {
        self.cx_hook(self.vt.uncovered, cx);
    }

    fn network_changed(&mut self, cx: &mut Cx) {
        self.cx_hook(self.vt.network_changed, cx);
    }

    fn front(&mut self, front: bool, cx: &mut Cx) {
        if let Some(h) = self.vt.front {
            // SAFETY: the app's hook.
            self.with(cx, |u, c| unsafe { h(u, c, front) });
        }
    }

    fn key(&mut self, key: Key, cx: &mut Cx) {
        if let Some(h) = self.vt.key {
            let k = abi::key_out(key);
            // SAFETY: the app's hook and a local key.
            self.with(cx, |u, c| unsafe { h(u, c, &k) });
        }
    }

    fn back(&mut self, cx: &mut Cx) -> bool {
        match self.vt.back {
            // SAFETY: the app's hook.
            Some(h) => self.with(cx, |u, c| unsafe { h(u, c) } != 0),
            None => true,
        }
    }

    fn command(&mut self, id: u32, step: Step, cx: &mut Cx) {
        if let Some(h) = self.vt.command {
            let s = abi::step_out(step);
            // SAFETY: the app's hook and a local step.
            self.with(cx, |u, c| unsafe { h(u, c, id, &s) });
        }
    }

    fn answer(&mut self, id: u32, answer: Answer, cx: &mut Cx) {
        if let Some(h) = self.vt.answer {
            let (kind, text) = abi::answer_out(&answer);
            let s = Str::of(text);
            // SAFETY: the app's hook; the text lives through the call.
            self.with(cx, |u, c| unsafe { h(u, c, id, kind, &s) });
        }
    }

    fn timer(&mut self, timer: Timer, cx: &mut Cx) {
        if let Some(h) = self.vt.timer {
            let id = embed::timer_id(timer);
            // SAFETY: the app's hook.
            self.with(cx, |u, c| unsafe { h(u, c, id) });
        }
    }

    fn job(&mut self, job: Job, event: JobEvent, cx: &mut Cx) {
        if let Some(h) = self.vt.job {
            let e = abi::job_out(&event);
            let id = embed::job_id(job);
            // SAFETY: the app's hook; the event lives through the call.
            self.with(cx, |u, c| unsafe { h(u, c, id, &e) });
        }
    }

    fn ready(&mut self, watch: Watch, cx: &mut Cx) {
        if let Some(h) = self.vt.ready {
            let id = embed::watch_id(watch);
            // SAFETY: the app's hook.
            self.with(cx, |u, c| unsafe { h(u, c, id) });
        }
    }

    fn opened(&mut self, paths: &[PathBuf], cx: &mut Cx) {
        if let Some(h) = self.vt.opened {
            // Paths as the filesystem has them: bytes, maybe not UTF-8.
            let strs: Vec<Str> = paths
                .iter()
                .map(|p| Str::of(p.as_os_str().as_bytes()))
                .collect();
            // SAFETY: the app's hook; the paths live through the call.
            self.with(cx, |u, c| unsafe { h(u, c, strs.as_ptr(), strs.len()) });
        }
    }

    fn low_memory(&mut self, level: u8, cx: &mut Cx) {
        if let Some(h) = self.vt.low_memory {
            // SAFETY: the app's hook.
            self.with(cx, |u, c| unsafe { h(u, c, level) });
        }
    }

    fn locked(&mut self, locked: bool, cx: &mut Cx) {
        if let Some(h) = self.vt.locked {
            // SAFETY: the app's hook.
            self.with(cx, |u, c| unsafe { h(u, c, locked) });
        }
    }

    fn pointer(&mut self, e: &Pointer, cx: &mut Cx) -> bool {
        let Some(h) = self.vt.pointer else {
            return false;
        };
        let p = abi::pointer_out(e);
        // SAFETY: the app's hook and a local event.
        self.with(cx, |u, c| unsafe { h(u, c, &p) } != 0)
    }
}
