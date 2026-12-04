//! The types that cross the boundary, laid out as `gh0st_app.h` has them,
//! and their conversions. Nothing here trusts what C hands over: lengths
//! are checked, bools are bytes, and unknown values map to nothing.

use gh0st_app::gfx::Rect;
use gh0st_app::{Answer, JobEvent, Key, Pointer, PointerKind, Sound, Step, Target, Tone};
use std::borrow::Cow;
use std::ffi::c_char;
use std::mem::size_of;

/// `gh0st_str`: UTF-8 by contract, never NUL terminated.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Str {
    pub ptr: *const c_char,
    pub len: usize,
}

impl Default for Str {
    fn default() -> Str {
        Str {
            ptr: std::ptr::null(),
            len: 0,
        }
    }
}

impl Str {
    /// Points at `b`, which must outlive every use of the result.
    pub fn of(b: &[u8]) -> Str {
        Str {
            ptr: b.as_ptr().cast(),
            len: b.len(),
        }
    }

    /// The bytes. Empty for a null pointer or a length no buffer can have.
    ///
    /// # Safety
    /// A non-null `ptr` must point at `len` readable bytes for `'a`.
    pub unsafe fn bytes<'a>(self) -> &'a [u8] {
        if self.ptr.is_null() || self.len == 0 || self.len > isize::MAX as usize {
            return &[];
        }
        // SAFETY: the caller's promise, and the length is in range.
        unsafe { std::slice::from_raw_parts(self.ptr.cast(), self.len) }
    }

    /// The text, with bytes that aren't UTF-8 as U+FFFD.
    ///
    /// # Safety
    /// As [`Str::bytes`].
    pub unsafe fn text<'a>(self) -> Cow<'a, str> {
        // SAFETY: passed on.
        String::from_utf8_lossy(unsafe { self.bytes() })
    }
}

/// `gh0st_rect`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RectC {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl From<Rect> for RectC {
    fn from(r: Rect) -> RectC {
        RectC {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }
}

/// The most a coordinate from C may be, either way: past any screen,
/// and far from where the canvas's sums overflow.
const COORD: i32 = 1 << 15;

/// A coordinate from C, kept in range.
pub fn coord(v: i32) -> i32 {
    v.clamp(-COORD, COORD)
}

impl From<RectC> for Rect {
    fn from(r: RectC) -> Rect {
        Rect::new(
            coord(r.x),
            coord(r.y),
            r.w.clamp(0, COORD),
            r.h.clamp(0, COORD),
        )
    }
}

/// `gh0st_key`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct KeyC {
    pub kind: u32,
    pub code: u32,
}

const UP: u32 = 1;
const DOWN: u32 = 2;
const LEFT: u32 = 3;
const RIGHT: u32 = 4;
const ENTER: u32 = 5;
const BACK: u32 = 6;
const TAB: u32 = 7;
const BACKSPACE: u32 = 8;
const DELETE: u32 = 9;
const SOFT: u32 = 10;
const CHAR: u32 = 11;
const CTRL: u32 = 12;
const ALT: u32 = 13;
const OTHER: u32 = 14;

pub fn key_out(k: Key) -> KeyC {
    let (kind, code) = match k {
        Key::Up => (UP, 0),
        Key::Down => (DOWN, 0),
        Key::Left => (LEFT, 0),
        Key::Right => (RIGHT, 0),
        Key::Enter => (ENTER, 0),
        Key::Back => (BACK, 0),
        Key::Tab => (TAB, 0),
        Key::Backspace => (BACKSPACE, 0),
        Key::Delete => (DELETE, 0),
        Key::Soft(n) => (SOFT, n as u32),
        Key::Char(c) => (CHAR, c as u32),
        Key::Ctrl(c) => (CTRL, c as u32),
        Key::Alt(c) => (ALT, c as u32),
        Key::Other(c) => (OTHER, c as u32),
        _ => (0, 0),
    };
    KeyC { kind, code }
}

/// The key a C struct names, or None for one this library doesn't know.
///
/// # Safety
/// A non-null `k` points at a `gh0st_key`.
pub unsafe fn key_in(k: *const KeyC) -> Option<Key> {
    // SAFETY: the caller's promise; read unaligned, as C may pack it.
    let k = unsafe { k.as_ref() }?;
    let ch = || char::from_u32(k.code);
    Some(match k.kind {
        UP => Key::Up,
        DOWN => Key::Down,
        LEFT => Key::Left,
        RIGHT => Key::Right,
        ENTER => Key::Enter,
        BACK => Key::Back,
        TAB => Key::Tab,
        BACKSPACE => Key::Backspace,
        DELETE => Key::Delete,
        SOFT => Key::Soft(u8::try_from(k.code).ok()?),
        CHAR => Key::Char(ch()?),
        CTRL => Key::Ctrl(ch()?),
        ALT => Key::Alt(ch()?),
        OTHER => Key::Other(u16::try_from(k.code).ok()?),
        _ => return None,
    })
}

/// `gh0st_step`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct StepC {
    pub kind: u32,
    pub n: u32,
}

pub fn step_out(s: Step) -> StepC {
    match s {
        Step::Run => StepC { kind: 1, n: 0 },
        Step::Prev => StepC { kind: 2, n: 0 },
        Step::Next => StepC { kind: 3, n: 0 },
        Step::Nth(n) => StepC {
            kind: 4,
            n: u32::try_from(n).unwrap_or(u32::MAX),
        },
        _ => StepC::default(),
    }
}

pub fn tone_in(t: u32) -> Tone {
    match t {
        1 => Tone::Ok,
        2 => Tone::Warning,
        3 => Tone::Critical,
        _ => Tone::Info,
    }
}

pub fn answer_out(a: &Answer) -> (u32, &[u8]) {
    match a {
        Answer::Yes(t) => (1, t.as_bytes()),
        Answer::No => (2, &[]),
        Answer::Also => (3, &[]),
        _ => (0, &[]),
    }
}

/// `gh0st_job_event`. The library fills it: fields only ever go on the end.
#[repr(C)]
pub struct JobEventC {
    pub kind: u32,
    pub has_code: bool,
    pub code: i32,
    pub line: Str,
}

pub fn job_out(e: &JobEvent) -> JobEventC {
    let mut c = JobEventC {
        kind: 0,
        has_code: false,
        code: 0,
        line: Str::default(),
    };
    match e {
        JobEvent::Line(l) => {
            c.kind = 1;
            c.line = Str::of(l.as_bytes());
        }
        JobEvent::Done(code) => {
            c.kind = 2;
            c.has_code = code.is_some();
            c.code = code.unwrap_or(0);
        }
        _ => {}
    }
    c
}

/// `gh0st_pointer`. The library fills it.
#[repr(C)]
pub struct PointerC {
    pub kind: u32,
    pub wheel: i32,
    pub x: i32,
    pub y: i32,
    pub has_raw: bool,
    pub raw: u32,
    pub rect: RectC,
    pub fraction: f32,
    pub from_x: i32,
    pub from_y: i32,
    pub touch: bool,
}

pub fn pointer_out(e: &Pointer) -> PointerC {
    let (kind, wheel) = match e.kind {
        PointerKind::Press => (1, 0),
        PointerKind::Release => (2, 0),
        PointerKind::Move => (3, 0),
        PointerKind::Wheel(n) => (4, n),
        PointerKind::Cancel => (5, 0),
        _ => (0, 0),
    };
    let raw = match e.target {
        Some(Target::Raw(id)) => Some(id),
        _ => None,
    };
    PointerC {
        kind,
        wheel,
        x: e.x,
        y: e.y,
        has_raw: raw.is_some(),
        raw: raw.unwrap_or(0),
        rect: e.rect.into(),
        fraction: e.fraction(),
        from_x: e.from.0,
        from_y: e.from.1,
        touch: e.touch,
    }
}

pub fn sound_in(s: u32) -> Option<Sound> {
    Some(match s {
        0 => Sound::Move,
        1 => Sound::Select,
        2 => Sound::Back,
        3 => Sound::Open,
        4 => Sound::Close,
        5 => Sound::Lock,
        6 => Sound::Unlock,
        7 => Sound::Error,
        8 => Sound::Notice,
        9 => Sound::Warn,
        10 => Sound::Boot,
        11 => Sound::Shutter,
        _ => return None,
    })
}

/// A struct the app filled, as far as its `size` says: the fields past
/// that keep their defaults, so an app built against an older header
/// sends what it knew. None for NULL or a size too small to hold `size`.
/// A field added to the header must make `sizeof` grow: one that fits in
/// the old tail padding leaves the size alone, and is read from whatever
/// that padding held.
///
/// # Safety
/// A non-null `p` points at a struct whose first field is a `size_t` and
/// which is at least that many bytes long.
pub unsafe fn versioned<T: Default>(p: *const T) -> Option<T> {
    if p.is_null() {
        return None;
    }
    // SAFETY: the first field is a size_t, by the caller's promise.
    let size = unsafe { p.cast::<usize>().read_unaligned() };
    if size < size_of::<usize>() {
        return None;
    }
    let mut out = T::default();
    // SAFETY: at most `size` bytes are read, all of them the app's, into
    // a T whose fields hold any bit pattern: integers, raw pointers,
    // nullable fn pointers and byte-wide bools only.
    unsafe {
        std::ptr::copy_nonoverlapping(
            p.cast::<u8>(),
            (&mut out as *mut T).cast::<u8>(),
            size.min(size_of::<T>()),
        );
    }
    Some(out)
}

/// `n` structs of a versioned type, each `size` apart as the first says.
///
/// # Safety
/// A non-null `p` points at `n` such structs, each as [`versioned`] wants.
pub unsafe fn versioned_slice<T: Default>(p: *const T, n: usize) -> Vec<T> {
    if p.is_null() || n == 0 {
        return Vec::new();
    }
    // SAFETY: the first struct's size_t, by the caller's promise.
    let stride = unsafe { p.cast::<usize>().read_unaligned() };
    if stride < size_of::<usize>() {
        return Vec::new();
    }
    (0..n)
        // SAFETY: element i starts i strides in, inside the app's array.
        .filter_map(|i| unsafe { versioned(p.cast::<u8>().add(i * stride).cast::<T>()) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // `b` must grow the struct: a field in One's tail padding would leave
    // the size alone, and old apps' padding holds anything.
    #[repr(C)]
    #[derive(Default)]
    struct Two {
        size: usize,
        a: u32,
        b: u64,
    }

    #[repr(C)]
    struct One {
        size: usize,
        a: u32,
    }

    #[test]
    fn a_short_struct_keeps_the_new_fields_default() {
        let old = One {
            size: size_of::<One>(),
            a: 7,
        };
        // SAFETY: a real One, read as far as its size.
        let t = unsafe { versioned((&old as *const One).cast::<Two>()) }.unwrap();
        assert_eq!((t.a, t.b), (7, 0));
    }

    #[test]
    fn keys_go_out_and_back() {
        for k in [Key::Up, Key::Soft(5), Key::Char('é'), Key::Other(224)] {
            let c = key_out(k);
            // SAFETY: a local KeyC.
            assert_eq!(unsafe { key_in(&c) }, Some(k));
        }
        let bad = KeyC {
            kind: CHAR,
            code: 0xD800,
        };
        // SAFETY: a local KeyC.
        assert_eq!(unsafe { key_in(&bad) }, None, "a surrogate is no char");
    }

    #[test]
    fn a_null_or_huge_string_is_empty() {
        let s = Str {
            ptr: b"x".as_ptr().cast(),
            len: usize::MAX,
        };
        // SAFETY: the length is refused before any read.
        assert_eq!(unsafe { s.text() }, "");
        // SAFETY: null is refused.
        assert_eq!(unsafe { Str::default().text() }, "");
    }
}
