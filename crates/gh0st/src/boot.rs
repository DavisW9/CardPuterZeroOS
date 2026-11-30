//! `gh0st boot`: the boot splash, run by `fb_load.service` as root. It waits
//! for the panel, turns it on with the mark already in the buffer, and moves
//! a bar under the mark until setup or the shell opens the panel
//! (docs/panel-driver.md, Boot).

// Off Linux only `--sim` runs.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use gh0st_core::rt;
use gh0st_ui::canvas::Canvas;
use gh0st_ui::geom::Rect;
use gh0st_ui::theme::Theme;
use gh0st_ui::widgets;
use std::path::Path;

const FB: &str = "/dev/fb_lcd";
/// The panel's DRM node, M5's udev name for it.
const DRM: &str = "/dev/dri/cardputer-zero-internal";

#[derive(Clone, Copy)]
struct Timing {
    /// One frame.
    frame: u64,
    /// The segment across and back.
    sweep: u64,
    /// The longest the bar moves; then it rests empty.
    run: u64,
}

const TIMING: Timing = Timing {
    frame: 40,
    sweep: 1400,
    run: 60_000,
};

/// With no panel by then, systemd hears ready anyway, so setup and the
/// shell's session start. The splash keeps waiting until `GIVE_UP`.
const READY_BY: u64 = 20_000;
const GIVE_UP: u64 = 120_000;

/// What the splash draws on: the panel, or a fake in tests.
trait Panel {
    fn try_exclusive(&mut self) -> bool;
    fn share(&mut self);
    fn flush_all(&mut self, c: &Canvas);
    fn flush(&mut self, c: &Canvas, area: Rect);
    fn present(&mut self);
}

impl Panel for gh0st_ui::fb::Framebuffer {
    fn try_exclusive(&mut self) -> bool {
        gh0st_ui::fb::Framebuffer::try_exclusive(self)
    }
    fn share(&mut self) {
        gh0st_ui::fb::Framebuffer::share(self)
    }
    fn flush_all(&mut self, c: &Canvas) {
        gh0st_ui::fb::Framebuffer::flush_all(self, c)
    }
    fn flush(&mut self, c: &Canvas, area: Rect) {
        gh0st_ui::fb::Framebuffer::flush(self, c, area);
    }
    fn present(&mut self) {
        gh0st_ui::fb::Framebuffer::present(self);
    }
}

/// What woke the animation.
enum Wake {
    Signal,
    /// Someone else opened the panel.
    Opened,
    Tick,
}

#[derive(Debug, PartialEq)]
enum Stop {
    Drawer,
    Signal,
    Time,
}

/// The segment's place, 0 to 255 and back, `elapsed` ms into the sweep.
fn phase(elapsed: u64, sweep: u64) -> u8 {
    let half = (sweep / 2).max(1);
    let t = elapsed % (half * 2);
    let t = if t < half { t } else { half * 2 - t };
    (t * 255 / half) as u8
}

/// Draws the first frame and lets `enable` turn the panel on under it.
/// None if a drawer already has the panel: it is on, and left alone.
fn first_frame<P: Panel>(
    p: &mut P,
    c: &mut Canvas,
    t: &Theme,
    enable: impl FnOnce(),
) -> Option<Rect> {
    if !p.try_exclusive() {
        return None;
    }
    let bar = widgets::splash(c, t, Some(0));
    p.flush_all(c);
    enable();
    p.present();
    p.share();
    Some(bar)
}

/// Moves the bar until `wait` reports a signal or an open, a drawer holds
/// the panel at a frame, or the run is over.
fn animate<P: Panel>(
    p: &mut P,
    c: &mut Canvas,
    t: &Theme,
    bar: Rect,
    start: u64,
    timing: Timing,
    mut wait: impl FnMut(u64) -> Wake,
) -> Stop {
    let end = start + timing.run;
    let mut next = start + timing.frame;
    loop {
        match wait(next.min(end)) {
            Wake::Signal => return Stop::Signal,
            Wake::Opened => return Stop::Drawer,
            Wake::Tick => {}
        }
        let now = rt::now_ms();
        if now < next.min(end) {
            continue;
        }
        if !p.try_exclusive() {
            return Stop::Drawer;
        }
        let last = now >= end;
        let ph = (!last).then(|| phase(now - start, timing.sweep));
        widgets::splash_bar(c, t, bar, ph);
        p.flush(c, bar);
        p.present();
        p.share();
        if last {
            return Stop::Time;
        }
        // A late wake skips frames rather than racing to catch up.
        next = now - (now - start) % timing.frame + timing.frame;
    }
}

pub fn main(args: &[String]) -> i32 {
    match args {
        [] => run(),
        [flag, dir] if flag == "--sim" => sim(Path::new(dir)),
        _ => {
            eprintln!("usage: gh0st boot [--sim DIR]");
            2
        }
    }
}

/// One sweep as PNGs, to look at on a host.
fn sim(dir: &Path) -> i32 {
    use gh0st_ui::display::{Display, Frames};
    let t = Theme::default();
    let (w, h) = (t.m.width, t.m.height);
    let mut frames = match Frames::new(dir.to_path_buf(), w, h) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("gh0st boot: {}: {e}", dir.display());
            return 1;
        }
    };
    let mut c = Canvas::new(w, h);
    let bar = widgets::splash(&mut c, &t, Some(0));
    frames.flush_all(&c);
    let mut ms = TIMING.frame;
    while ms <= TIMING.sweep {
        widgets::splash_bar(&mut c, &t, bar, Some(phase(ms, TIMING.sweep)));
        frames.flush(&c, bar);
        ms += TIMING.frame;
    }
    widgets::splash_bar(&mut c, &t, bar, None);
    frames.flush(&c, bar);
    0
}

#[cfg(not(target_os = "linux"))]
fn run() -> i32 {
    eprintln!("gh0st boot: the panel needs Linux; try --sim DIR");
    2
}

#[cfg(target_os = "linux")]
fn run() -> i32 {
    linux::run()
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::PathBuf;

    pub fn run() -> i32 {
        let start = rt::now_ms();
        let sig = match rt::Signals::install(&[libc::SIGTERM, libc::SIGINT]) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("gh0st boot: signals: {e}");
                rt::notify("READY=1");
                return 0;
            }
        };
        let mut ready = false;
        let mut say_ready = || {
            if !ready {
                rt::notify("READY=1");
                ready = true;
            }
        };
        let found = wait_for(
            &[Path::new(FB), Path::new(DRM)],
            sig.fd(),
            start + READY_BY,
            start + GIVE_UP,
            &mut say_ready,
        );
        if !found {
            say_ready();
            eprintln!("gh0st boot: no panel by {} ms", rt::now_ms());
            return 0;
        }
        let panel_at = rt::now_ms();
        let mut fb = match gh0st_ui::fb::Framebuffer::open(Path::new(FB)) {
            Ok(f) => f,
            Err(e) => {
                say_ready();
                eprintln!("gh0st boot: {FB}: {e}");
                return 0;
            }
        };
        // Added after our own open, so it reports only a drawer's.
        let opened = Inotify::new().and_then(|i| {
            i.watch(Path::new(FB), libc::IN_OPEN)?;
            Ok(i)
        });
        let t = Theme::default();
        let mut c = Canvas::new(fb.width, fb.height);
        let Some(bar) = first_frame(&mut fb, &mut c, &t, enable) else {
            say_ready();
            eprintln!("gh0st boot: the panel was taken by {panel_at} ms");
            return 0;
        };
        say_ready();
        let shown_at = rt::now_ms();
        let opened_fd = opened.as_ref().ok().map(|i| i.fd.as_raw_fd());
        let stop = animate(&mut fb, &mut c, &t, bar, shown_at, TIMING, |deadline| {
            let mut fds = vec![rt::pollfd(sig.fd())];
            fds.extend(opened_fd.map(rt::pollfd));
            if rt::wait(&mut fds, Some(deadline)).is_err() {
                return Wake::Signal;
            }
            if rt::readable(&fds[0]) {
                sig.drain();
                return Wake::Signal;
            }
            if fds.get(1).is_some_and(rt::readable) {
                return Wake::Opened;
            }
            Wake::Tick
        });
        eprintln!(
            "gh0st boot: panel at {panel_at} ms, shown at {shown_at} ms, {stop:?} at {} ms",
            rt::now_ms()
        );
        0
    }

    /// Opening and closing the DRM node once makes the kernel restore
    /// fbdev's mode (lastclose), which turns the pipe on. Its first send is
    /// what fbdev holds: the splash.
    fn enable() {
        if let Err(e) = std::fs::OpenOptions::new().read(true).write(true).open(DRM) {
            eprintln!("gh0st boot: {DRM}: {e}");
        }
    }

    /// Blocks until every path exists, a signal comes, or `give_up`. Calls
    /// `ready` at `ready_by`. Wakes only when a directory on the way gains
    /// an entry. True once they all exist.
    pub(super) fn wait_for(
        paths: &[&Path],
        sig: RawFd,
        ready_by: u64,
        give_up: u64,
        ready: &mut dyn FnMut(),
    ) -> bool {
        let Ok(ino) = Inotify::new() else {
            return paths.iter().all(|p| p.exists());
        };
        loop {
            // A watch for each path's nearest directory that exists. Added
            // before the check, so an entry made in between still wakes us.
            for p in paths {
                if let Some(dir) = nearest_dir(p) {
                    let _ = ino.watch(&dir, libc::IN_CREATE | libc::IN_MOVED_TO);
                }
            }
            if paths.iter().all(|p| p.exists()) {
                return true;
            }
            let now = rt::now_ms();
            if now >= give_up {
                return false;
            }
            if now >= ready_by {
                ready();
            }
            let deadline = if now >= ready_by { give_up } else { ready_by };
            let mut fds = [rt::pollfd(sig), rt::pollfd(ino.fd.as_raw_fd())];
            if rt::wait(&mut fds, Some(deadline)).is_err() || rt::readable(&fds[0]) {
                return false;
            }
            if rt::readable(&fds[1]) {
                ino.drain();
            }
        }
    }

    /// The deepest directory above `p` that exists.
    fn nearest_dir(p: &Path) -> Option<PathBuf> {
        p.ancestors()
            .skip(1)
            .find(|d| d.is_dir())
            .map(Path::to_path_buf)
    }

    pub(super) struct Inotify {
        pub fd: OwnedFd,
    }

    impl Inotify {
        pub fn new() -> std::io::Result<Inotify> {
            // SAFETY: inotify_init1 takes flags only.
            let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: a new fd that only this struct owns.
            Ok(Inotify {
                fd: unsafe { OwnedFd::from_raw_fd(fd) },
            })
        }

        pub fn watch(&self, path: &Path, mask: u32) -> std::io::Result<()> {
            let mut c = path.as_os_str().as_bytes().to_vec();
            c.push(0);
            // SAFETY: a NUL-terminated path that outlives the call.
            let wd = unsafe {
                libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr() as *const _, mask)
            };
            if wd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        }

        /// Reads every queued event. Callers only care that one came.
        pub fn drain(&self) {
            let mut buf = [0u8; 4096];
            loop {
                // SAFETY: reading into a local buffer of its stated size.
                let n = unsafe {
                    libc::read(
                        self.fd.as_raw_fd(),
                        buf.as_mut_ptr() as *mut libc::c_void,
                        buf.len(),
                    )
                };
                if n <= 0 {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum Ev {
        All,
        Bar(Rect),
        Present,
        Enable,
    }

    type Log = std::rc::Rc<std::cell::RefCell<Vec<Ev>>>;

    /// Takes the lock until `taken_at` frames have been drawn, then a
    /// drawer holds it.
    struct Fake {
        taken_at: Option<usize>,
        log: Log,
        frames: usize,
        exclusive: bool,
    }

    impl Fake {
        fn new(taken_at: Option<usize>) -> Fake {
            Fake {
                taken_at,
                log: Log::default(),
                frames: 0,
                exclusive: false,
            }
        }
        fn events(&self) -> std::cell::Ref<'_, Vec<Ev>> {
            self.log.borrow()
        }
    }

    impl Panel for Fake {
        fn try_exclusive(&mut self) -> bool {
            self.exclusive = self.taken_at.is_none_or(|n| self.frames < n);
            self.exclusive
        }
        fn share(&mut self) {
            self.exclusive = false;
        }
        fn flush_all(&mut self, _: &Canvas) {
            assert!(self.exclusive, "drawn without the lock");
            self.frames += 1;
            self.log.borrow_mut().push(Ev::All);
        }
        fn flush(&mut self, _: &Canvas, area: Rect) {
            assert!(self.exclusive, "drawn without the lock");
            self.frames += 1;
            self.log.borrow_mut().push(Ev::Bar(area));
        }
        fn present(&mut self) {
            self.log.borrow_mut().push(Ev::Present);
        }
    }

    const FAST: Timing = Timing {
        frame: 1,
        sweep: 10,
        run: 10_000,
    };

    fn setup() -> (Theme, Canvas) {
        let t = Theme::default();
        let c = Canvas::new(t.m.width, t.m.height);
        (t, c)
    }

    #[test]
    fn a_drawer_already_there_gets_no_frame() {
        let (t, mut c) = setup();
        let mut p = Fake::new(Some(0));
        let log = p.log.clone();
        assert!(first_frame(&mut p, &mut c, &t, || log.borrow_mut().push(Ev::Enable)).is_none());
        assert!(
            p.events().is_empty(),
            "the panel is on: no frame, no modeset"
        );
    }

    #[test]
    fn the_panel_turns_on_under_the_first_frame() {
        let (t, mut c) = setup();
        let mut p = Fake::new(None);
        let log = p.log.clone();
        assert!(first_frame(&mut p, &mut c, &t, || log.borrow_mut().push(Ev::Enable)).is_some());
        assert_eq!(*p.events(), vec![Ev::All, Ev::Enable, Ev::Present]);
    }

    #[test]
    fn a_drawer_stops_it_with_no_frame_after() {
        let (t, mut c) = setup();
        let mut p = Fake::new(Some(4));
        let bar = first_frame(&mut p, &mut c, &t, || {}).unwrap();
        let stop = animate(&mut p, &mut c, &t, bar, rt::now_ms(), FAST, |d| {
            while rt::now_ms() < d {}
            Wake::Tick
        });
        assert_eq!(stop, Stop::Drawer);
        assert_eq!(p.frames, 4);
        let bars = p.events().iter().filter(|e| **e == Ev::Bar(bar)).count();
        assert_eq!(bars, 3, "after the first frame, only the bar is sent");
    }

    #[test]
    fn an_open_or_a_signal_stops_it_at_once() {
        let (t, mut c) = setup();
        for (wake, want) in [(Wake::Opened, Stop::Drawer), (Wake::Signal, Stop::Signal)] {
            let mut p = Fake::new(None);
            let bar = first_frame(&mut p, &mut c, &t, || {}).unwrap();
            let mut wake = Some(wake);
            let stop = animate(&mut p, &mut c, &t, bar, rt::now_ms(), FAST, |_| {
                wake.take().unwrap_or(Wake::Tick)
            });
            assert_eq!(stop, want);
            assert_eq!(p.frames, 1, "nothing drawn after the first frame");
        }
    }

    #[test]
    fn at_the_end_the_bar_rests_empty() {
        let (t, mut c) = setup();
        let mut p = Fake::new(None);
        let bar = first_frame(&mut p, &mut c, &t, || {}).unwrap();
        let timing = Timing {
            frame: 5,
            sweep: 50,
            run: 30,
        };
        let stop = animate(&mut p, &mut c, &t, bar, rt::now_ms(), timing, |d| {
            while rt::now_ms() < d {}
            Wake::Tick
        });
        assert_eq!(stop, Stop::Time);
        let mut rest = Canvas::new(t.m.width, t.m.height);
        widgets::splash(&mut rest, &t, None);
        assert!(
            c.pixels() == rest.pixels(),
            "the last frame is the rest frame"
        );
    }

    #[test]
    fn the_segment_sweeps_across_and_back() {
        assert_eq!(phase(0, 1400), 0);
        assert_eq!(phase(700, 1400), 255);
        assert_eq!(phase(1400, 1400), 0);
        assert!(phase(350, 1400) > 120 && phase(350, 1400) < 135);
        assert_eq!(phase(350, 1400), phase(1050, 1400));
    }

    #[test]
    fn frames_differ_only_in_the_bar() {
        let t = Theme::default();
        let mut a = Canvas::new(t.m.width, t.m.height);
        let bar = widgets::splash(&mut a, &t, Some(0));
        for ph in [Some(128), Some(255), None] {
            let mut b = Canvas::new(t.m.width, t.m.height);
            widgets::splash(&mut b, &t, ph);
            for y in 0..t.m.height {
                for x in 0..t.m.width {
                    if a.get(x, y) != b.get(x, y) {
                        assert!(bar.contains(x, y), "{x},{y} changed outside the bar");
                    }
                }
            }
        }
    }

    #[test]
    fn the_mark_and_bar_sit_centred() {
        let t = Theme::default();
        let mut c = Canvas::new(t.m.width, t.m.height);
        let bar = widgets::splash(&mut c, &t, None);
        let (mut x0, mut x1, mut y0) = (i32::MAX, 0, i32::MAX);
        for y in 0..bar.y {
            for x in 0..t.m.width {
                if c.get(x, y) != t.c.bg {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                }
            }
        }
        let mid = t.m.width - 1;
        assert!((x0 + x1 - mid).abs() <= 1, "mark spans {x0}..{x1}");
        assert!((bar.x * 2 + bar.w - t.m.width).abs() <= 1);
        let below = t.m.height - bar.bottom();
        assert!((y0 - below).abs() <= 1, "top {y0}, bottom {below}");
        let accent = (bar.x..bar.right()).filter(|&x| c.get(x, bar.y + 1) == t.c.accent);
        assert_eq!(accent.count(), 0, "the rest frame has no segment");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn it_waits_for_the_devices_and_a_rename_counts() {
        let dir = std::env::temp_dir().join(format!("gh0st-boot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (fb, drm) = (dir.join("fb_lcd"), dir.join("dri/card"));
        let (fb2, dri) = (fb.clone(), dir.join("dri"));
        let maker = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            std::fs::create_dir(&dri).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            std::fs::write(dri.join("tmp"), b"").unwrap();
            std::fs::rename(dri.join("tmp"), dri.join("card")).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            std::fs::write(&fb2, b"").unwrap();
        });
        let (r, _w) = rt::pipe().unwrap();
        use std::os::fd::AsRawFd;
        let now = rt::now_ms();
        let mut readied = 0;
        let found = linux::wait_for(
            &[&fb, &drm],
            r.as_raw_fd(),
            now + 20,
            now + 10_000,
            &mut || readied += 1,
        );
        maker.join().unwrap();
        assert!(found);
        assert!(readied > 0, "ready went out while the panel was missing");
        assert!(
            rt::now_ms() < now + 5_000,
            "woken by the events, not the give-up"
        );
        let none = linux::wait_for(
            &[&dir.join("never")],
            r.as_raw_fd(),
            0,
            rt::now_ms() + 30,
            &mut || {},
        );
        assert!(!none);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
