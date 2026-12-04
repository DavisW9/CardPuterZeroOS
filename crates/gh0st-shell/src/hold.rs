//! A key held to confirm, as the SDK's held chip: the chip fills, and at
//! the end the action runs. The switcher's All and the notifications'
//! All use it. It lasts only while the key is down.

use gh0st_core::esc::FRAME_MS;

/// How long the key is held.
pub const HOLD_MS: u64 = 700;
/// A frame of the fill.
pub const HOLD_FRAME_MS: u64 = 40;

/// What a tick did to the hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldTick {
    Idle,
    /// The fill grew: redraw.
    Fill,
    /// Held to the end by key `code`.
    Done(u16),
}

#[derive(Clone, Copy, Debug)]
struct Run {
    code: u16,
    start: u64,
    next: u64,
    pc: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HeldKey {
    run: Option<Run>,
}

impl HeldKey {
    /// Starts while key `code` is down.
    pub fn start(&mut self, code: u16, now: u64) {
        self.run = Some(Run {
            code,
            start: now,
            next: now + HOLD_FRAME_MS,
            pc: 0,
        });
    }

    pub fn holding(&self) -> bool {
        self.run.is_some()
    }

    pub fn cancel(&mut self) {
        self.run = None;
    }

    /// How full, 0 to 100, while held.
    pub fn fill(&self) -> Option<u8> {
        self.run.map(|r| r.pc)
    }

    /// Key `code` came up. True if that ended a hold before it was done.
    pub fn let_go(&mut self, code: u16) -> bool {
        let early = self.run.is_some_and(|r| r.code == code);
        if early {
            self.run = None;
        }
        early
    }

    /// When the hold next needs a tick: its next frame, or its end.
    pub fn at(&self) -> Option<u64> {
        self.run.map(|r| r.next.min(r.start + HOLD_MS))
    }

    pub fn tick(&mut self, now: u64) -> HoldTick {
        let Some(r) = self.run.as_mut() else {
            return HoldTick::Idle;
        };
        if now >= r.start + HOLD_MS {
            let code = r.code;
            self.run = None;
            return HoldTick::Done(code);
        }
        if now < r.next {
            return HoldTick::Idle;
        }
        r.pc = ((now - r.start) * 100 / HOLD_MS) as u8;
        r.next = now + HOLD_FRAME_MS;
        HoldTick::Fill
    }
}

/// Tab held this long locks: on home and in the switcher at once, over an
/// app when Tab comes up.
pub const LOCK_HOLD_MS: u64 = 3000;
/// Over an app, when the strip says to keep holding.
pub const LOCK_HINT_MS: u64 = 1500;

/// Tab held over an app, timed from the raw keys: the app gets Tab too. Any
/// other key down spoils it until Tab comes up again.
#[derive(Clone, Copy, Debug, Default)]
pub struct TabHold {
    since: Option<u64>,
    hinted: bool,
    done: bool,
    /// The last update, for the next frame of the strip's line.
    at: u64,
}

/// What a tick of the Tab hold asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabStep {
    /// Held long enough: lock once every key is up.
    pub lock: bool,
}

impl TabHold {
    /// A raw key event: `value` 1 down, 0 up, 2 a repeat. `alone`: no
    /// other key is down.
    pub fn key(&mut self, code: u16, value: i32, now: u64, alone: bool) {
        use gh0st_core::keys::code::TAB;
        match (code == TAB, value) {
            (_, 2) => {}
            (true, 1) if alone => {
                *self = TabHold {
                    since: Some(now),
                    ..TabHold::default()
                };
            }
            // Once the lock is due it stays due: its strip says to let go.
            (true, 0) if self.done => {}
            (true, 0) | (_, 1) => *self = TabHold::default(),
            _ => {}
        }
    }

    pub fn update(&mut self, now: u64) -> TabStep {
        self.at = now;
        let Some(t) = self.since else {
            return TabStep::default();
        };
        if !self.done && now >= t + LOCK_HOLD_MS {
            self.done = true;
            return TabStep { lock: true };
        }
        self.hinted |= now >= t + LOCK_HINT_MS;
        TabStep::default()
    }

    /// What the strip shows once the hint is due: whether to let go, and
    /// how far the line has run, 0 to 1000.
    pub fn phase(&self, now: u64) -> Option<(bool, u16)> {
        let t = self.since?;
        if self.done {
            return Some((true, 1000));
        }
        let held = now.saturating_sub(t).min(LOCK_HOLD_MS);
        self.hinted
            .then_some((false, (held * 1000 / LOCK_HOLD_MS) as u16))
    }

    /// The hint, the line's frames and the lock, only while Tab is down.
    pub fn next_at(&self) -> Option<u64> {
        let t = self.since?;
        match (self.hinted, self.done) {
            (_, true) => None,
            (true, false) => Some((self.at + FRAME_MS).min(t + LOCK_HOLD_MS)),
            (false, false) => Some(t + LOCK_HINT_MS),
        }
    }

    pub fn reset(&mut self) {
        *self = TabHold::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gh0st_core::keys::code::TAB;

    #[test]
    fn tab_held_hints_fills_then_locks_once() {
        let mut h = TabHold::default();
        assert_eq!(h.next_at(), None);
        h.key(TAB, 1, 1000, true);
        assert_eq!(h.next_at(), Some(1000 + LOCK_HINT_MS));
        assert_eq!(h.update(2000), TabStep::default());
        assert_eq!(h.phase(2000), None, "no strip yet");
        h.update(1000 + LOCK_HINT_MS);
        assert_eq!(h.phase(1000 + LOCK_HINT_MS), Some((false, 500)));
        assert_eq!(h.next_at(), Some(1000 + LOCK_HINT_MS + FRAME_MS));
        h.update(3990);
        assert_eq!(h.next_at(), Some(1000 + LOCK_HOLD_MS));
        assert!(h.update(1000 + LOCK_HOLD_MS).lock);
        assert_eq!(h.update(9000), TabStep::default(), "once");
        assert_eq!(h.phase(9000), Some((true, 1000)), "let go to lock");
        assert_eq!(h.next_at(), None);
        h.key(TAB, 0, 9000, true);
        assert_eq!(
            h.phase(9000),
            Some((true, 1000)),
            "the strip stays for the lock"
        );
    }

    #[test]
    fn another_key_spoils_the_hold_until_tab_comes_up() {
        let mut h = TabHold::default();
        h.key(TAB, 1, 0, true);
        h.update(LOCK_HINT_MS);
        h.key(16, 1, 1600, false);
        assert_eq!(h.phase(1600), None, "the strip goes");
        assert_eq!(h.update(LOCK_HOLD_MS), TabStep::default());
        assert_eq!(h.next_at(), None);
        let mut chord = TabHold::default();
        chord.key(TAB, 1, 0, false);
        assert_eq!(
            chord.next_at(),
            None,
            "Tab with another key down never starts"
        );
    }

    const FOUR: u16 = 5;

    #[test]
    fn a_hold_fills_then_ends_and_no_deadline_outlives_it() {
        let mut h = HeldKey::default();
        h.start(FOUR, 1000);
        assert_eq!(h.at(), Some(1000 + HOLD_FRAME_MS));
        assert_eq!(h.tick(1020), HoldTick::Idle);
        assert_eq!(h.tick(1040), HoldTick::Fill);
        assert_eq!(h.fill(), Some(5));
        assert_eq!(h.tick(1000 + HOLD_MS), HoldTick::Done(FOUR));
        assert!(!h.holding());
        assert_eq!(h.at(), None);
        assert!(!h.let_go(FOUR));
    }

    #[test]
    fn only_its_own_key_lets_go() {
        let mut h = HeldKey::default();
        h.start(FOUR, 0);
        assert!(!h.let_go(FOUR + 1));
        assert!(h.let_go(FOUR));
        assert_eq!(h.at(), None);
    }
}
