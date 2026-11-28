//! Lists and drives the windows of the compositor at `$WAYLAND_DISPLAY`:
//!
//!   windows                 list them
//!   windows watch           print each change until the compositor goes
//!   windows focus|close|min|max|restore ID
//!   windows power on|off

use gh0st_wayland::{Change, Client, conn};
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = conn::socket_path() else {
        eprintln!("windows: XDG_RUNTIME_DIR is not set");
        return ExitCode::FAILURE;
    };
    let mut c = match Client::connect(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("windows: {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let id = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok();
    let r = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => {
            list(&c);
            Ok(())
        }
        ["watch"] => watch(&mut c),
        ["power", "on"] => c.set_power(true),
        ["power", "off"] => c.set_power(false),
        [verb, w] if id(w).is_some() => {
            let w = id(w).unwrap_or_default();
            match *verb {
                "focus" => c.activate(w),
                "close" => c.close(w),
                "min" => c.set_minimized(w, true),
                "max" => c.set_maximized(w, true),
                "restore" => c.set_maximized(w, false),
                _ => {
                    eprintln!("windows: unknown verb {verb}");
                    return ExitCode::from(2);
                }
            }
        }
        _ => {
            eprintln!("usage: windows [watch | focus|close|min|max|restore ID | power on|off]");
            return ExitCode::from(2);
        }
    };
    // Wait until the compositor has it: it drops a client that hangs up
    // without reading what it sent.
    let r = r.and_then(|_| c.roundtrip());
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("windows: {e}");
            ExitCode::FAILURE
        }
    }
}

fn list(c: &Client) {
    println!(
        "power control: {}",
        if c.has_power() { "yes" } else { "no" }
    );
    for w in c.windows() {
        let mut flags = String::new();
        for (on, f) in [
            (w.activated, 'A'),
            (w.maximized, 'M'),
            (w.minimized, 'm'),
            (w.fullscreen, 'F'),
        ] {
            flags.push(if on { f } else { '-' });
        }
        println!("{:x}  {flags}  {:<20}  {}", w.id, w.app_id, w.title);
    }
}

fn watch(c: &mut Client) -> gh0st_wayland::Result<()> {
    list(c);
    loop {
        let mut pfd = libc::pollfd {
            fd: c.fd(),
            events: libc::POLLIN | if c.wants_write() { libc::POLLOUT } else { 0 },
            revents: 0,
        };
        // SAFETY: one pollfd we own.
        unsafe { libc::poll(&mut pfd, 1, -1) };
        for ch in c.dispatch()? {
            match ch {
                Change::Windows => {
                    println!("--");
                    list(c);
                }
                other => println!("{other:?}"),
            }
        }
    }
}
