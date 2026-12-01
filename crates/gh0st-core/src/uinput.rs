//! A keyboard of an app's own. A sandboxed app sees no input device but
//! this one, at the path stock apps open; the shell types into it only
//! while the app is in front, so no app reads the keys typed into another
//! or into the shell, and none can type into another (`docs/isolation.md`).
//!
//! Root makes it (`gh0st-helper app-keyboard`), since `/dev/uinput` is
//! root's; the shell holds the descriptor, and the device goes when it
//! closes it.

use std::io;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};

/// The name each one has: udev keeps it off every seat by it.
pub const NAME: &str = "gh0st app keyboard";

#[cfg(test)]
const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
/// `KEY_MAX + 1` bits.
#[cfg(target_os = "linux")]
const KEY_BITS: usize = 96;

/// `struct input_event` on 64-bit Linux.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct InputEvent {
    sec: i64,
    usec: i64,
    kind: u16,
    code: u16,
    value: i32,
}

/// Types `code` going down (1), up (0) or repeating (2), and the sync after
/// it. False if the device is gone.
pub fn send_key(fd: RawFd, code: u16, value: i32) -> bool {
    let events = [
        InputEvent {
            kind: EV_KEY,
            code,
            value,
            ..InputEvent::default()
        },
        InputEvent::default(),
    ];
    let bytes = std::mem::size_of_val(&events);
    // SAFETY: writes two whole input_event structs from the stack.
    let n = unsafe { libc::write(fd, events.as_ptr().cast(), bytes) };
    n == bytes as isize
}

/// A virtual keyboard with the keys of the keyboard at `like`, and the name
/// of its event node (`event7`). Root only.
#[cfg(target_os = "linux")]
pub fn keyboard_like(like: &Path) -> io::Result<(OwnedFd, String)> {
    use std::os::fd::FromRawFd;
    /// `EVIOCGBIT(EV_KEY, KEY_BITS)`.
    const EVIOCGBIT_KEY: libc::c_ulong =
        0x8000_0000 | ((KEY_BITS as libc::c_ulong) << 16) | (0x45 << 8) | 0x21;
    const UI_DEV_CREATE: libc::c_ulong = 0x5501;
    /// `_IOW('U', 3, struct uinput_setup)`, 92 bytes.
    const UI_DEV_SETUP: libc::c_ulong = 0x405c_5503;
    const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
    const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
    /// `UI_GET_SYSNAME(64)`.
    const UI_GET_SYSNAME: libc::c_ulong = 0x8040_552c;
    const BUS_VIRTUAL: u16 = 0x06;

    #[repr(C)]
    struct Setup {
        bustype: u16,
        vendor: u16,
        product: u16,
        version: u16,
        name: [u8; 80],
        ff_effects_max: u32,
    }

    let real = std::fs::File::open(like)?;
    let mut bits = [0u8; KEY_BITS];
    // SAFETY: EVIOCGBIT writes at most KEY_BITS bytes into a local array.
    if unsafe { libc::ioctl(real.as_raw_fd(), EVIOCGBIT_KEY as _, bits.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let path = c"/dev/uinput";
    // SAFETY: opens a constant path.
    let raw = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_WRONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a descriptor just opened, ours alone.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    let ioctl_int = |req: libc::c_ulong, v: libc::c_int| -> io::Result<()> {
        // SAFETY: the UI_SET_* requests take an int by value.
        match unsafe { libc::ioctl(fd.as_raw_fd(), req as _, v) } {
            r if r < 0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    };
    // Keys only: no autorepeat of its own, as the real one's repeats are
    // passed on as they come.
    ioctl_int(UI_SET_EVBIT, EV_KEY as libc::c_int)?;
    for code in keys_in(&bits) {
        ioctl_int(UI_SET_KEYBIT, code as libc::c_int)?;
    }
    let mut setup = Setup {
        bustype: BUS_VIRTUAL,
        vendor: 0,
        product: 0,
        version: 1,
        name: [0; 80],
        ff_effects_max: 0,
    };
    setup.name[..NAME.len()].copy_from_slice(NAME.as_bytes());
    // SAFETY: UI_DEV_SETUP reads one struct uinput_setup from the stack.
    if unsafe { libc::ioctl(fd.as_raw_fd(), UI_DEV_SETUP as _, &setup) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: UI_DEV_CREATE takes no argument.
    if unsafe { libc::ioctl(fd.as_raw_fd(), UI_DEV_CREATE as _) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut sys = [0u8; 64];
    // SAFETY: UI_GET_SYSNAME writes at most 64 bytes into a local array.
    if unsafe { libc::ioctl(fd.as_raw_fd(), UI_GET_SYSNAME as _, sys.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let end = sys.iter().position(|&b| b == 0).unwrap_or(sys.len());
    let sysname = String::from_utf8_lossy(&sys[..end]).into_owned();
    let event = event_of(&Path::new("/sys/devices/virtual/input").join(&sysname))
        .ok_or_else(|| io::Error::other(format!("{sysname}: no event node")))?;
    Ok((fd, event))
}

#[cfg(not(target_os = "linux"))]
pub fn keyboard_like(_: &Path) -> io::Result<(OwnedFd, String)> {
    Err(io::ErrorKind::Unsupported.into())
}

/// The `eventN` under an input device's sysfs folder.
#[cfg(target_os = "linux")]
fn event_of(dir: &Path) -> Option<String> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        (name.starts_with("event") && name[5..].bytes().all(|b| b.is_ascii_digit())).then_some(name)
    })
}

/// An event node's name as the helper says it: `event` and digits only, so
/// it can't name anything else under /dev/input.
pub fn node_of(name: &str) -> Option<PathBuf> {
    let digits = name.strip_prefix("event")?;
    (!digits.is_empty() && digits.len() < 6 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| Path::new("/dev/input").join(name))
}

/// The key codes set in an evdev key bitmap.
#[cfg(target_os = "linux")]
fn keys_in(bits: &[u8]) -> Vec<u16> {
    let mut out = Vec::new();
    for (i, &b) in bits.iter().enumerate() {
        for bit in 0..8 {
            if b & (1 << bit) != 0 {
                out.push((i * 8 + bit) as u16);
            }
        }
    }
    out
}

/// What a sandbox shows of /dev/input for an app with its own keyboard at
/// `node`: that node alone, under the names the device's keyboard has.
pub struct Input {
    pub empty: Vec<PathBuf>,
    pub dirs: Vec<PathBuf>,
    pub devices: Vec<(PathBuf, PathBuf)>,
    pub symlinks: Vec<(PathBuf, PathBuf)>,
}

/// The device keyboard's names, which stock apps open by path.
pub const BY_PATH: &str = crate::evdev::DEFAULT_DEVICE;
pub const ALIAS: &str = "/dev/input/cardputer-zero-internal";

pub fn sandbox_input(node: &Path) -> Input {
    let name = node.file_name().map(PathBuf::from).unwrap_or_default();
    Input {
        empty: vec!["/dev/input".into()],
        dirs: vec!["/dev/input/by-path".into()],
        devices: vec![(node.to_path_buf(), node.to_path_buf())],
        symlinks: vec![
            (Path::new("..").join(&name), BY_PATH.into()),
            (name, ALIAS.into()),
        ],
    }
}

/// Waits up to `ms` for udev to make `node` and open it to the input group.
pub fn wait_node(node: &Path, ms: u64) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let end = crate::rt::now_ms() + ms;
    loop {
        if std::fs::metadata(node).is_ok_and(|m| m.permissions().mode() & 0o040 != 0) {
            return true;
        }
        if crate::rt::now_ms() >= end {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Keeps `fd` from leaking into children: the shell holds it alone.
pub fn cloexec(fd: &OwnedFd) {
    // SAFETY: F_SETFD on a descriptor we own.
    unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_event_name_becomes_a_node() {
        assert_eq!(node_of("event7"), Some(PathBuf::from("/dev/input/event7")));
        for bad in [
            "event",
            "event7/../x",
            "../event7",
            "mouse0",
            "event-1",
            "event1234567",
        ] {
            assert_eq!(node_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_sandbox_shows_the_own_keyboard_under_the_device_s_names() {
        let i = sandbox_input(Path::new("/dev/input/event9"));
        assert_eq!(i.empty, [PathBuf::from("/dev/input")]);
        assert_eq!(
            i.devices,
            [(
                PathBuf::from("/dev/input/event9"),
                PathBuf::from("/dev/input/event9")
            )]
        );
        assert!(
            i.symlinks
                .contains(&(PathBuf::from("../event9"), PathBuf::from(BY_PATH)))
        );
        assert!(
            i.symlinks
                .contains(&(PathBuf::from("event9"), PathBuf::from(ALIAS)))
        );
    }

    #[test]
    fn a_key_goes_out_with_its_sync() {
        let mut p = [0; 2];
        // SAFETY: a pipe into a local array.
        assert_eq!(unsafe { libc::pipe(p.as_mut_ptr()) }, 0);
        assert!(send_key(p[1], 30, 1));
        let mut buf = [InputEvent::default(); 2];
        // SAFETY: reads two whole structs into a local array.
        let n = unsafe { libc::read(p[0], buf.as_mut_ptr().cast(), std::mem::size_of_val(&buf)) };
        assert_eq!(n as usize, std::mem::size_of_val(&buf));
        assert_eq!((buf[0].kind, buf[0].code, buf[0].value), (EV_KEY, 30, 1));
        assert_eq!((buf[1].kind, buf[1].code), (EV_SYN, 0));
        // SAFETY: both ends are ours.
        unsafe {
            libc::close(p[0]);
            libc::close(p[1]);
        }
    }
}
