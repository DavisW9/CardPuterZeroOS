//! Keys from a script on stdin, for `--sim DIR` runs on a host (the shell and
//! every SDK app). One step per line:
//!
//! ```text
//! s                 tap a key: a letter, digit or a name (enter, esc, tab...)
//! fn+z              tap with a modifier held (fn, shift, ctrl, alt)
//! type notes        tap each character
//! down esc          press and hold
//! up esc            release
//! wait 3500         let time pass, in milliseconds
//! move 40 60        the pointer to x 40, y 60, in screen pixels
//! click 40 60       move there, press the button and let it go
//! press 40 60       move there and press; `release X Y` lets go there
//! wheel 40 60 2     turn the wheel over it: 2 notches down, -2 up
//! rclick 40 60      the right button there: the menu
//! rdown 40 60       the right button down there; `rup X Y` lets it go
//! mclick 40 60      the middle button there: back
//! back 40 60        a side button for back there
//! mdown 40 60       the middle button down there; `mup X Y` lets it go
//! touch press 40 60 a finger: `touch` before move, click, press, release
//! cancel            the mouse is pulled out with its button down
//! # comment
//! ```

use crate::keys::{self, code};
use crate::pointer::{self, Kind};
use std::collections::VecDeque;
use std::os::fd::RawFd;

/// One step of a script, due at its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A key event: code and value, as evdev's.
    Key(u16, i32),
    Pointer(pointer::Event),
}

const TAP_GAP_MS: u64 = 30;

pub struct Script {
    fd: RawFd,
    buf: Vec<u8>,
    queue: VecDeque<(u64, Step)>,
    /// When the last queued event happens; later lines follow it.
    cursor: u64,
    /// Where the last pointer line left the pointer: a line there again
    /// makes no motion, as a still mouse sends none.
    at: Option<(i32, i32)>,
    eof: bool,
}

impl Script {
    pub fn stdin() -> Script {
        let _ = crate::rt::set_nonblock_cloexec(0);
        Script {
            fd: 0,
            buf: Vec::new(),
            queue: VecDeque::new(),
            cursor: 0,
            at: None,
            eof: false,
        }
    }

    /// A script given as text, already ended: for tests.
    pub fn from_text(text: &str) -> Script {
        let mut s = Script {
            fd: -1,
            buf: Vec::new(),
            queue: VecDeque::new(),
            cursor: 0,
            at: None,
            eof: true,
        };
        for l in text.lines() {
            s.parse(l.trim(), 0);
        }
        s
    }

    /// Every queued step, in order, without times.
    pub fn drain_all(&mut self) -> Vec<Step> {
        self.queue.drain(..).map(|(_, s)| s).collect()
    }

    /// Stdin until it ends, then nothing (poll ignores a negative fd).
    pub fn fd(&self) -> RawFd {
        if self.eof { -1 } else { self.fd }
    }

    /// Done once the script has ended, every key is sent and a trailing
    /// `wait` has run out, so a session can end on a settled frame.
    pub fn finished(&self, now: u64) -> bool {
        self.eof && self.queue.is_empty() && now >= self.cursor
    }

    pub fn next_at(&self) -> Option<u64> {
        match self.queue.front() {
            Some(e) => Some(e.0),
            None if self.eof => Some(self.cursor),
            None => None,
        }
    }

    pub fn read(&mut self, now: u64) {
        let mut chunk = [0u8; 4096];
        loop {
            // SAFETY: reading into a local buffer of its stated size.
            let n = unsafe {
                libc::read(
                    self.fd,
                    chunk.as_mut_ptr() as *mut libc::c_void,
                    chunk.len(),
                )
            };
            if n == 0 {
                self.eof = true;
                break;
            }
            if n < 0 {
                break;
            }
            self.buf.extend_from_slice(&chunk[..n as usize]);
        }
        while let Some(i) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=i).collect();
            self.parse(String::from_utf8_lossy(&line).trim(), now);
        }
        if self.eof && !self.buf.is_empty() {
            let line = String::from_utf8_lossy(&std::mem::take(&mut self.buf))
                .trim()
                .to_string();
            self.parse(&line, now);
        }
    }

    fn at(&mut self, now: u64) -> u64 {
        self.cursor = self.cursor.max(now) + TAP_GAP_MS;
        self.cursor
    }

    fn push(&mut self, now: u64, code: u16, value: i32) {
        self.step(now, Step::Key(code, value));
    }

    fn step(&mut self, now: u64, s: Step) {
        let t = self.at(now);
        self.queue.push_back((t, s));
    }

    /// `move`, `click`, `press`, `release`, `wheel`, `rclick`, `mclick`,
    /// `back`, `mdown`, `mup`, `rdown`, `rup` and `cancel`, each after `touch` for a finger, or false if
    /// `verb` is none of them.
    fn pointer(&mut self, now: u64, verb: &str, rest: &str) -> bool {
        let (verb, rest, cursor) = match verb {
            "touch" => {
                let (v, r) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                (v, r, false)
            }
            _ => (verb, rest, true),
        };
        if verb == "cancel" {
            let (x, y) = self.at.unwrap_or((0, 0));
            let e = pointer::Event {
                kind: Kind::Cancel,
                x,
                y,
                cursor,
            };
            self.step(now, Step::Pointer(e));
            return true;
        }
        let n: Vec<i32> = rest
            .split_whitespace()
            .map_while(|w| w.parse().ok())
            .collect();
        let kinds: &[Kind] = match (verb, n.len()) {
            ("move", 2) => &[Kind::Move],
            ("click", 2) => &[Kind::Move, Kind::Press, Kind::Release],
            ("press", 2) => &[Kind::Move, Kind::Press],
            ("release", 2) => &[Kind::Move, Kind::Release],
            ("wheel", 3) => &[Kind::Move, Kind::Wheel(n[2])],
            ("rclick", 2) => &[Kind::Move, Kind::Menu, Kind::MenuUp],
            ("rdown", 2) => &[Kind::Move, Kind::Menu],
            ("rup", 2) => &[Kind::Move, Kind::MenuUp],
            ("mclick" | "back", 2) => &[Kind::Move, Kind::Back, Kind::BackUp],
            ("mdown", 2) => &[Kind::Move, Kind::Back],
            ("mup", 2) => &[Kind::Move, Kind::BackUp],
            (
                "move" | "click" | "press" | "release" | "wheel" | "rclick" | "mclick" | "back"
                | "mdown" | "mup" | "rdown" | "rup",
                _,
            ) => {
                eprintln!(
                    "sim: {verb} wants x and y{}",
                    if verb == "wheel" { " and notches" } else { "" }
                );
                return true;
            }
            _ => return false,
        };
        let moved = self.at != Some((n[0], n[1]));
        self.at = Some((n[0], n[1]));
        for &kind in kinds.iter().filter(|&&k| moved || k != Kind::Move) {
            let e = pointer::Event {
                kind,
                x: n[0],
                y: n[1],
                cursor,
            };
            self.step(now, Step::Pointer(e));
        }
        true
    }

    fn tap(&mut self, now: u64, code: u16) {
        self.push(now, code, 1);
        self.push(now, code, 0);
    }

    fn parse(&mut self, line: &str, now: u64) {
        if line.is_empty() || line.starts_with('#') {
            return;
        }
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        if self.pointer(now, verb, rest) {
            return;
        }
        match verb {
            "wait" => self.cursor = self.cursor.max(now) + rest.trim().parse::<u64>().unwrap_or(0),
            "type" => {
                for c in rest.chars() {
                    if let Some(k) = keys::code_for_char(c.to_ascii_lowercase()) {
                        let shift = c.is_ascii_uppercase();
                        if shift {
                            self.push(now, code::LEFTSHIFT, 1);
                        }
                        self.tap(now, k);
                        if shift {
                            self.push(now, code::LEFTSHIFT, 0);
                        }
                    }
                }
            }
            // Alone, they are the arrows.
            "down" | "up" if !rest.is_empty() => match keys::code_for_name(rest.trim()) {
                Some(k) => self.push(now, k, (verb == "down") as i32),
                None => eprintln!("sim: unknown key {rest:?}"),
            },
            _ => {
                let parts: Vec<&str> = line.split('+').collect();
                let Some((key, mods)) = parts.split_last() else {
                    return;
                };
                let codes: Option<Vec<u16>> = mods
                    .iter()
                    .chain(std::iter::once(key))
                    .map(|n| keys::code_for_name(n))
                    .collect();
                let Some(codes) = codes else {
                    eprintln!("sim: unknown key {line:?}");
                    return;
                };
                let Some((k, mods)) = codes.split_last() else {
                    return;
                };
                for &m in mods {
                    self.push(now, m, 1);
                }
                self.tap(now, *k);
                for &m in mods.iter().rev() {
                    self.push(now, m, 0);
                }
            }
        }
    }

    /// Steps whose time has come.
    pub fn steps(&mut self, now: u64, out: &mut Vec<Step>) {
        while let Some(&(at, s)) = self.queue.front() {
            if at > now {
                break;
            }
            self.queue.pop_front();
            out.push(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(text: &str) -> Vec<(u16, i32)> {
        let mut s = Script {
            fd: -1,
            buf: Vec::new(),
            queue: VecDeque::new(),
            cursor: 0,
            at: None,
            eof: true,
        };
        for l in text.lines() {
            s.parse(l.trim(), 0);
        }
        s.queue
            .into_iter()
            .filter_map(|(_, s)| match s {
                Step::Key(c, v) => Some((c, v)),
                Step::Pointer(_) => None,
            })
            .collect()
    }

    #[test]
    fn taps_chords_and_holds() {
        assert_eq!(script("s"), [(31, 1), (31, 0)]);
        assert_eq!(
            script("fn+z"),
            [(code::FN, 1), (44, 1), (44, 0), (code::FN, 0)]
        );
        assert_eq!(script("down esc\nup esc"), [(code::ESC, 1), (code::ESC, 0)]);
        assert_eq!(script("type Ab").len(), 6);
        assert_eq!(
            script("down\nup"),
            [
                (code::DOWN, 1),
                (code::DOWN, 0),
                (code::UP, 1),
                (code::UP, 0)
            ],
            "alone, the arrows"
        );
    }

    #[test]
    fn wait_pushes_later_steps_out() {
        let mut s = Script {
            fd: -1,
            buf: Vec::new(),
            queue: VecDeque::new(),
            cursor: 0,
            at: None,
            eof: true,
        };
        s.parse("down esc", 1000);
        s.parse("wait 3500", 1000);
        s.parse("up esc", 1000);
        let times: Vec<u64> = s.queue.iter().map(|e| e.0).collect();
        assert_eq!(times[1] - times[0], 3500 + TAP_GAP_MS);
    }

    #[test]
    fn pointer_lines_move_and_press_where_they_say() {
        let mut s = Script::from_text("click 40 60\nwheel 1 2 -3\nrelease 5\ncancel\nesc");
        let steps = s.drain_all();
        let kinds: Vec<(Kind, i32, i32)> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Pointer(e) => Some((e.kind, e.x, e.y)),
                Step::Key(..) => None,
            })
            .collect();
        assert_eq!(
            kinds,
            [
                (Kind::Move, 40, 60),
                (Kind::Press, 40, 60),
                (Kind::Release, 40, 60),
                (Kind::Move, 1, 2),
                (Kind::Wheel(-3), 1, 2),
                (Kind::Cancel, 1, 2),
            ]
        );
        assert_eq!(
            steps.last(),
            Some(&Step::Key(code::ESC, 0)),
            "a short line is not a key"
        );
        let mut s = Script::from_text("rclick 3 4\nmclick 3 4\nback 5 6\ntouch press 7 8");
        let evs: Vec<pointer::Event> = s
            .drain_all()
            .into_iter()
            .filter_map(|s| match s {
                Step::Pointer(e) => Some(e),
                Step::Key(..) => None,
            })
            .collect();
        let kinds: Vec<Kind> = evs.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Move,
                Kind::Menu,
                Kind::MenuUp,
                Kind::Back,
                Kind::BackUp,
                Kind::Move,
                Kind::Back,
                Kind::BackUp,
                Kind::Move,
                Kind::Press
            ]
        );
        assert!(evs[..8].iter().all(|e| e.cursor));
        assert!(!evs[9].cursor, "a finger draws no cursor");
        let mut s = Script::from_text("mdown 3 4\nmup 3 4");
        let kinds: Vec<Kind> = s
            .drain_all()
            .into_iter()
            .filter_map(|s| match s {
                Step::Pointer(e) => Some(e.kind),
                Step::Key(..) => None,
            })
            .collect();
        assert_eq!(kinds, [Kind::Move, Kind::Back, Kind::BackUp]);
        // In order with the keys around them.
        let mut s = Script::from_text("s\nmove 1 1\ns");
        let mut out = Vec::new();
        s.steps(u64::MAX, &mut out);
        assert!(matches!(out[2], Step::Pointer(_)), "{out:?}");
    }
}
