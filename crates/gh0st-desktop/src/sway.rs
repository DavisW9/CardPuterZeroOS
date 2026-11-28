//! sway, the session's compositor: its config, made from the palette at
//! each start, and its IPC, for what Wayland has no protocol for
//! (floating, fullscreen, the keys that open the bar's menu).
//!
//! The IPC socket runs any command as the user. Apps never reach it: the
//! sandbox binds only the Wayland socket, and their env drops `SWAYSOCK`.

use crate::look::{self, hex};
use crate::session::{Backdrop, Mode};
use gh0st_ui::theme::Palette;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

/// The config, relative to the run folder.
pub const CONFIG: &str = "sway/config";
/// Env names that lead to the IPC socket, never passed to an app.
pub const SOCKET_ENV: [&str; 2] = ["SWAYSOCK", "I3SOCK"];
/// What a binding sends us instead of running a program: `nop gh0st menu`.
pub const NOP_PREFIX: &str = "gh0st ";

/// `"text"` for sway's config parser.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The keys: Alt for the device's keyboard, which has no Super, and Super
/// for one plugged in. `nop gh0st ...` reaches the Desktop app over IPC.
pub const KEYS: &[(&str, &str)] = &[
    ("Mod1+Tab", "focus next"),
    ("Mod1+Shift+Tab", "focus prev"),
    ("Mod1+F4", "kill"),
    ("Mod1+space", "nop gh0st menu"),
    ("Mod1+Return", "exec /usr/bin/gh0st-desktop launch foot"),
    ("Mod1+Left", "focus left"),
    ("Mod1+Right", "focus right"),
    ("Mod1+Up", "focus up"),
    ("Mod1+Down", "focus down"),
    ("Mod1+Shift+Left", "move left"),
    ("Mod1+Shift+Right", "move right"),
    ("Mod1+Shift+Up", "move up"),
    ("Mod1+Shift+Down", "move down"),
    ("Mod4+d", "nop gh0st menu"),
    ("Mod4+Return", "exec /usr/bin/gh0st-desktop launch foot"),
    ("Mod4+q", "kill"),
    ("Mod4+f", "fullscreen toggle"),
    ("Mod4+Shift+space", "floating toggle"),
    ("Mod4+w", "layout tabbed"),
    ("Mod4+e", "layout toggle split"),
    ("Mod4+Left", "focus left"),
    ("Mod4+Right", "focus right"),
    ("Mod4+Up", "focus up"),
    ("Mod4+Down", "focus down"),
    ("Mod4+Shift+Left", "move left"),
    ("Mod4+Shift+Right", "move right"),
    ("Mod4+Shift+Up", "move up"),
    ("Mod4+Shift+Down", "move down"),
];

/// The whole config. Windows tile with thin gaps, the wallpaper framing
/// each like a card; a lone window fills the TV edge to edge. No title
/// bars: the bar names every window. Tabbed and stacked layouts keep their
/// tab titles, where the middle button closes and the right one floats or
/// tiles. Dialogs and device apps (a fixed size) float, and drag with Alt
/// held: the device has no Super key.
pub fn config(p: &Palette, run: &Path, mode: Mode, backdrop: &Backdrop) -> String {
    let mut s = String::from("# Written by gh0st-desktop at each start.\n");
    s.push_str(&format!(
        "font pango:{} {}\n",
        look::UI_FONT,
        look::FONT_SIZE
    ));
    s.push_str(
        "xwayland enable\n\
         default_border pixel 1\n\
         default_floating_border pixel 1\n\
         titlebar_border_thickness 1\n\
         titlebar_padding 8 4\n\
         title_align left\n\
         gaps inner 6\n\
         smart_gaps on\n\
         smart_borders on\n\
         focus_follows_mouse no\n\
         floating_modifier Mod1 normal\n",
    );
    s.push_str(&format!(
        "seat * xcursor_theme {} {}\n\
         seat * hide_cursor when-typing enable\n",
        look::CURSOR,
        look::CURSOR_SIZE
    ));
    // border, background, text, indicator, child border. One border
    // role: `border`, `accent` on the focused window, `critical` when urgent.
    // The background and text are the tab titles' in tabbed and stacked.
    let rows = [
        ("focused", p.accent, p.surface, p.fg, p.accent, p.accent),
        ("focused_inactive", p.border, p.bg, p.fg, p.border, p.border),
        ("unfocused", p.border, p.bg, p.muted, p.border, p.border),
        (
            "urgent",
            p.critical,
            p.critical,
            p.accent_fg,
            p.critical,
            p.critical,
        ),
    ];
    for (class, b, bg, t, i, c) in rows {
        s.push_str(&format!(
            "client.{class} {} {} {} {} {}\n",
            hex(b),
            hex(bg),
            hex(t),
            hex(i),
            hex(c)
        ));
    }
    if let Mode::Fixed(w, h) = mode {
        s.push_str(&format!("output * mode {w}x{h}\n"));
    }
    match backdrop {
        Backdrop::Picture(path) => s.push_str(&format!(
            "output * bg {} fill\n",
            quoted(&path.to_string_lossy())
        )),
        Backdrop::Colour(c) => s.push_str(&format!("output * bg {} solid_color\n", hex(*c))),
    }
    s.push_str("for_window [app_id=\"^gh0st-panel-\"] floating enable\n");
    s.push_str("bindsym button2 kill\nbindsym button3 floating toggle\n");
    for (key, action) in KEYS {
        s.push_str(&format!("bindsym {key} {action}\n"));
    }
    s.push_str(&format!(
        "exec sh {}\n",
        quoted(&run.join(crate::session::AUTOSTART).to_string_lossy())
    ));
    s
}

/// i3-ipc's message types we send.
const RUN_COMMAND: u32 = 0;
const SUBSCRIBE: u32 = 2;
/// Events have the top bit set; binding is event 5.
const EVENT_BINDING: u32 = 0x8000_0005;
const MAGIC: &[u8; 6] = b"i3-ipc";
/// No reply or event of ours comes near this: a longer one is a fault.
const MAX_PAYLOAD: usize = 64 * 1024;

/// One IPC connection in the page's poll loop: commands go out as the
/// socket takes them, and only binding events come back as anything.
pub struct Ipc {
    sock: UnixStream,
    out: Vec<u8>,
    inbuf: Vec<u8>,
}

impl Ipc {
    pub fn connect(path: &Path) -> io::Result<Ipc> {
        let sock = UnixStream::connect(path)?;
        sock.set_nonblocking(true)?;
        Ok(Ipc {
            sock,
            out: Vec::new(),
            inbuf: Vec::new(),
        })
    }

    pub fn fd(&self) -> RawFd {
        self.sock.as_raw_fd()
    }

    pub fn wants_write(&self) -> bool {
        !self.out.is_empty()
    }

    fn queue(&mut self, kind: u32, payload: &str) {
        self.out.extend_from_slice(MAGIC);
        self.out
            .extend_from_slice(&(payload.len() as u32).to_ne_bytes());
        self.out.extend_from_slice(&kind.to_ne_bytes());
        self.out.extend_from_slice(payload.as_bytes());
    }

    /// Runs `cmd`, as a binding would. The reply is read and dropped.
    pub fn command(&mut self, cmd: &str) -> io::Result<()> {
        self.queue(RUN_COMMAND, cmd);
        self.flush()
    }

    /// Asks for binding events: our `nop gh0st ...` keys.
    pub fn watch_bindings(&mut self) -> io::Result<()> {
        self.queue(SUBSCRIBE, "[\"binding\"]");
        self.flush()
    }

    /// Writes what the socket takes now.
    pub fn flush(&mut self) -> io::Result<()> {
        while !self.out.is_empty() {
            match self.sock.write(&self.out) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.out.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Reads what came. Returns the `nop gh0st ...` words of the bindings
    /// pressed, `menu` for `nop gh0st menu`. Err once sway has gone.
    pub fn read(&mut self) -> io::Result<Vec<String>> {
        let mut buf = [0u8; 4096];
        loop {
            match self.sock.read(&mut buf) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.inbuf.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
            if self.inbuf.len() > MAX_PAYLOAD + 14 {
                break;
            }
        }
        parse(&mut self.inbuf)
    }
}

/// Takes whole messages off the front of `buf`, leaving a partial one.
fn parse(buf: &mut Vec<u8>) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    loop {
        if buf.len() < 14 {
            return Ok(out);
        }
        if &buf[..6] != MAGIC {
            return Err(io::Error::other("sway IPC: bad magic"));
        }
        let len = u32::from_ne_bytes([buf[6], buf[7], buf[8], buf[9]]) as usize;
        let kind = u32::from_ne_bytes([buf[10], buf[11], buf[12], buf[13]]);
        if len > MAX_PAYLOAD {
            return Err(io::Error::other("sway IPC: message too long"));
        }
        if buf.len() < 14 + len {
            return Ok(out);
        }
        if kind == EVENT_BINDING {
            let body = String::from_utf8_lossy(&buf[14..14 + len]);
            if let Some(word) = nop_word(&body) {
                out.push(word);
            }
        }
        buf.drain(..14 + len);
    }
}

/// `menu` from a binding event whose command is `nop gh0st menu`. Sway
/// writes the command as a JSON string; ours hold no escapes.
fn nop_word(body: &str) -> Option<String> {
    let key = "\"command\":";
    let at = body.find(key)? + key.len();
    let rest = body[at..].trim_start().strip_prefix('"')?;
    let cmd = &rest[..rest.find('"')?];
    let word = cmd.strip_prefix("nop ")?.trim().strip_prefix(NOP_PREFIX)?;
    let ok = !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then(|| word.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gh0st_ui::theme;

    fn frame(kind: u32, body: &str) -> Vec<u8> {
        let mut v = MAGIC.to_vec();
        v.extend_from_slice(&(body.len() as u32).to_ne_bytes());
        v.extend_from_slice(&kind.to_ne_bytes());
        v.extend_from_slice(body.as_bytes());
        v
    }

    #[test]
    fn the_config_carries_the_palette_mode_and_backdrop() {
        let p = theme::named(None);
        let run = Path::new("/run/user/1000/gh0st-desktop");
        let c = config(
            &p,
            run,
            Mode::Fixed(1280, 720),
            &Backdrop::Picture("/h/my \"pic\".png".into()),
        );
        assert!(c.contains("output * mode 1280x720\n"));
        assert!(c.contains("output * bg \"/h/my \\\"pic\\\".png\" fill\n"));
        assert!(c.contains(&format!("client.focused {}", hex(p.accent))));
        assert!(c.contains("bindsym button2 kill\n"));
        assert!(c.contains("bindsym Mod4+d nop gh0st menu\n"));
        assert!(c.contains("exec sh \"/run/user/1000/gh0st-desktop/autostart\"\n"));
        assert!(c.contains("for_window [app_id=\"^gh0st-panel-\"] floating enable"));
        let auto = config(&p, run, Mode::Auto, &Backdrop::Colour(0));
        assert!(!auto.contains("output * mode"));
        assert!(auto.contains("output * bg #000000 solid_color\n"));
    }

    #[test]
    fn every_key_is_bound_once() {
        let mut keys: Vec<_> = KEYS.iter().map(|(k, _)| *k).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n);
    }

    #[test]
    fn binding_events_give_our_words_and_nothing_else() {
        let mut buf = frame(RUN_COMMAND, "[{\"success\":true}]");
        buf.extend(frame(
            EVENT_BINDING,
            "{\"change\":\"run\",\"binding\":{\"command\":\"nop gh0st menu\",\"symbol\":\"d\"}}",
        ));
        buf.extend(frame(
            EVENT_BINDING,
            "{\"binding\":{\"command\": \"focus left\"}}",
        ));
        buf.extend(frame(
            EVENT_BINDING,
            "{\"binding\":{\"command\":\"nop gh0st ../x\"}}",
        ));
        let half = frame(
            EVENT_BINDING,
            "{\"binding\":{\"command\":\"nop gh0st menu\"}}",
        );
        buf.extend_from_slice(&half[..20]);
        assert_eq!(parse(&mut buf).unwrap(), ["menu"]);
        assert_eq!(buf.len(), 20, "a partial message waits");
        buf.extend_from_slice(&half[20..]);
        assert_eq!(parse(&mut buf).unwrap(), ["menu"]);
        assert!(buf.is_empty());
    }

    #[test]
    fn a_bad_or_huge_message_is_a_fault() {
        let mut bad = frame(EVENT_BINDING, "{}");
        bad[0] = b'x';
        assert!(parse(&mut bad).is_err());
        let mut huge = MAGIC.to_vec();
        huge.extend_from_slice(&((MAX_PAYLOAD + 1) as u32).to_ne_bytes());
        huge.extend_from_slice(&0u32.to_ne_bytes());
        assert!(parse(&mut huge).is_err());
    }
}
