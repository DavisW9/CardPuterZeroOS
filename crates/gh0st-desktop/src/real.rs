//! The TV for real: labwc through `session`, its windows, keys and pointer
//! through our Wayland client, and HDMI plugging through uevents. Nothing
//! polls: the page watches the fds `fds` names.

use crate::menu::Entry;
use crate::session::{self, Mode, Paths, Running, Settings};
use crate::tv::{Phase, Tv, Window, WindowId};
use gh0st_app::watch::DirWatch;
use gh0st_core::sandbox;
use gh0st_wayland::Client;
use std::ffi::OsString;
use std::os::fd::RawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const DRM: &str = "/sys/class/drm";

pub struct Real {
    paths: Option<Paths>,
    running: Option<Running>,
    /// labwc's pid, until the page adopts it.
    fresh: Option<i32>,
    /// The run folder, until autostart says where to connect.
    dir: Option<DirWatch>,
    client: Option<Client>,
    display: Option<String>,
    #[cfg(target_os = "linux")]
    uevents: Option<gh0st_core::status::Watch>,
    connected: bool,
    stopping: bool,
    error: Option<String>,
    /// The device is locked: the session is, as soon as we reach it.
    locked: bool,
    /// Input reached the session lately, or idle is held off.
    active: bool,
    /// The shell's cgroup, where each app gets its own.
    cgroups: Option<sandbox::Cgroups>,
}

/// The command that starts `app` on the TV at `display`: in its sandbox,
/// in its own cgroup beside the Desktop's, with the session's env. Fails
/// closed: an app expected in its sandbox never starts outside it.
pub fn command(
    paths: &Paths,
    display: &str,
    cgroups: Option<&sandbox::Cgroups>,
    app: &Entry,
) -> Result<Command, String> {
    let runtime = paths
        .run
        .parent()
        .unwrap_or(Path::new("/run"))
        .to_path_buf();
    let base_data = std::env::var("XDG_DATA_DIRS").ok();
    let base_config = std::env::var("XDG_CONFIG_DIRS").ok();
    let env = session::env(paths, base_data.as_deref(), base_config.as_deref());
    let inner: Vec<OsString> = std::iter::once(app.program)
        .chain(app.args.iter().copied())
        .map(OsString::from)
        .collect();
    let argv = sandboxed(paths, &runtime, display, app, &inner)
        .ok_or_else(|| format!("Couldn't open {}: no sandbox", app.label))?;
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .envs(
            env.into_iter()
                .filter(|(k, _)| !k.starts_with("WLR_") && !k.starts_with("LIBSEAT")),
        )
        .env("WAYLAND_DISPLAY", display)
        .env("PULSE_PROP", format!("gh0st.app={}", app.id))
        .env_remove("DISPLAY")
        // Our link to the shell is ours alone.
        .env_remove(gh0st_core::link::ENV)
        .current_dir(&paths.home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // A session of its own, as labwc starts apps: the Desktop's group
        // signals never reach it.
        .process_group(0);
    if std::env::var_os("LANG").is_none() {
        cmd.env("LANG", "C.UTF-8");
    }
    if let Some(cg) = cgroups.and_then(|c| c.make(app.id)) {
        join_cgroup(&mut cmd, &cg).map_err(|e| e.to_string())?;
    }
    Ok(cmd)
}

/// The bwrap command for `app` on the TV: the usual sandbox with the
/// user's switches for it, plus the session's socket and look, and none of
/// the device's input or displays.
fn sandboxed(
    paths: &Paths,
    runtime: &Path,
    display: &str,
    app: &Entry,
    inner: &[OsString],
) -> Option<Vec<OsString>> {
    if !Path::new(sandbox::BWRAP).exists() {
        return None;
    }
    let host = sandbox::Host::read(&paths.home, runtime);
    let config = gh0st_core::config::Config::load(&paths.config);
    let grants = grants_for(&config, app.id);
    let user = gh0st_core::notify::user_dir();
    let _ = std::fs::create_dir_all(sandbox::notice_dir(&user, app.id));
    let binds = [runtime.join(display)];
    let ro = [paths.run.clone()];
    let hide = hidden_nodes(Path::new("/dev"));
    let empty = [PathBuf::from("/dev/input")];
    let extra = sandbox::Extra {
        binds: &binds,
        ro_binds: &ro,
        hide: &hide,
        empty: &empty,
    };
    sandbox::argv_with(&host, grants, app.id, &user, inner, &extra)
}

/// The user's switches for a TV app, by its desktop id, else everything on.
pub fn grants_for(c: &gh0st_core::config::Config, id: &str) -> sandbox::Grants {
    let file = format!("{id}.desktop");
    let get = |leaf: &str| {
        c.get_bool(&gh0st_core::apps::app_key(&file, leaf))
            .unwrap_or(true)
    };
    sandbox::Grants {
        network: get("network"),
        camera: get("camera"),
        mic: get("mic"),
        input: false,
    }
}

/// The framebuffers and DRM cards: a window on the TV draws through
/// Wayland, and must not take a display. Symlinks (`fb_lcd`,
/// `cardputer-zero-internal`) are left: bwrap can't mount over one, and
/// the node each names is masked.
pub fn hidden_nodes(dev: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for (dir, prefix) in [(dev.to_path_buf(), "fb"), (dev.join("dri"), "card")] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let name = e.file_name();
                let name = name.to_string_lossy();
                let link = e.file_type().is_ok_and(|t| t.is_symlink());
                if name.starts_with(prefix) && !link {
                    v.push(dir.join(&*name));
                }
            }
        }
    }
    v.push(dev.join("uinput"));
    v.sort();
    v
}

/// Makes the child join `cgroup` before exec.
fn join_cgroup(cmd: &mut Command, cgroup: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let procs = std::ffi::CString::new(cgroup.join("cgroup.procs").as_os_str().as_bytes())
        .map_err(std::io::Error::other)?;
    // SAFETY: open, write and close are async-signal-safe, and the path was
    // built before the fork. Best effort, as the shell's: an app left out of
    // its cgroup still runs.
    unsafe {
        cmd.pre_exec(move || {
            let fd = libc::open(procs.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC);
            if fd >= 0 {
                libc::write(fd, b"0".as_ptr().cast(), 1);
                libc::close(fd);
            }
            Ok(())
        });
    }
    Ok(())
}

/// How long without input before the TV counts as not in use: the panel's
/// dark time, or a minute when the panel never goes dark.
fn idle_ms() -> u32 {
    let c = gh0st_core::config::Config::load(&gh0st_core::config::default_path());
    c.dark_ms().unwrap_or(60_000).clamp(10_000, 3_600_000) as u32
}

/// Whether a display is on an HDMI connector of the HDMI card.
pub fn hdmi_connected(drm: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(drm) else {
        return false;
    };
    rd.flatten().any(|e| {
        let name = e.file_name();
        let name = name.to_string_lossy();
        name.starts_with("card0-HDMI")
            && std::fs::read_to_string(e.path().join("status"))
                .is_ok_and(|s| s.trim() == "connected")
    })
}

impl Real {
    pub fn new() -> Real {
        let paths = Paths::from_env().ok();
        Real {
            error: paths
                .is_none()
                .then(|| "No runtime folder: is the session bus up?".to_string()),
            paths,
            running: None,
            fresh: None,
            dir: None,
            client: None,
            display: None,
            #[cfg(target_os = "linux")]
            uevents: gh0st_core::status::Watch::uevents().ok(),
            connected: hdmi_connected(Path::new(DRM)),
            stopping: false,
            locked: false,
            active: false,
            cgroups: sandbox::Cgroups::of_shell(),
        }
    }

    /// Connects once autostart has written the display's name.
    fn try_connect(&mut self) {
        let (Some(paths), None) = (&self.paths, &self.client) else {
            return;
        };
        let Ok(name) = std::fs::read_to_string(paths.run.join(session::DISPLAY_FILE)) else {
            return;
        };
        let name = name.trim().to_string();
        let Some(runtime) = paths.run.parent() else {
            return;
        };
        match Client::connect(&runtime.join(&name)) {
            Ok(c) => {
                self.client = Some(c);
                self.display = Some(name);
                self.dir = None;
                // Just started: in use until idle for the panel's dark time.
                self.active = true;
                let ms = idle_ms();
                self.with_client(|c| c.watch_idle(ms));
                if self.locked {
                    self.with_client(|c| c.lock());
                }
            }
            Err(e) => self.error = Some(format!("Can't reach the desktop: {e}")),
        }
    }

    /// Drops the TV apps' cgroups that are empty: after a session, and
    /// before the next in case one was left. The kernel refuses one that
    /// still holds a process.
    fn sweep_cgroups(&self) {
        if let Some(c) = &self.cgroups {
            for a in crate::menu::APPS {
                c.remove(a.id);
            }
        }
    }

    /// Sends what waits, and reads what came; a dead connection is
    /// dropped, and labwc's exit follows. True if anything changed.
    fn flush(&mut self) -> bool {
        let Some(c) = &mut self.client else {
            return false;
        };
        match c.dispatch() {
            Ok(changes) => {
                for ch in &changes {
                    if let gh0st_wayland::Change::Idle(idle) = ch {
                        self.active = !idle;
                    }
                }
                !changes.is_empty()
            }
            Err(_) => {
                self.client = None;
                self.active = false;
                true
            }
        }
    }

    fn with_client(&mut self, f: impl FnOnce(&mut Client) -> gh0st_wayland::Result<()>) {
        if let Some(c) = &mut self.client {
            let _ = f(c);
        }
        self.flush();
    }
}

impl Default for Real {
    fn default() -> Real {
        Real::new()
    }
}

impl Tv for Real {
    fn phase(&self) -> Phase {
        if self.stopping {
            Phase::Stopping
        } else if self.client.is_some() {
            Phase::On
        } else if self.running.is_some() {
            Phase::Starting
        } else if self.connected {
            Phase::Off
        } else {
            Phase::Unplugged
        }
    }

    fn windows(&self) -> Vec<Window> {
        self.client
            .as_ref()
            .map(|c| c.windows())
            .unwrap_or_default()
    }

    fn error(&self) -> Option<String> {
        self.error.clone()
    }

    fn start(&mut self, mode: Mode) {
        let Some(paths) = self.paths.clone() else {
            return;
        };
        if self.running.is_some() {
            return;
        }
        self.sweep_cgroups();
        self.error = None;
        let mut s = Settings::read(&paths.config);
        s.mode = mode;
        match session::start(&paths, &s) {
            Ok(r) => {
                self.fresh = Some(r.pid);
                self.running = Some(r);
                self.dir = DirWatch::new(&paths.run).ok();
                self.try_connect();
            }
            Err(e) => self.error = Some(format!("The desktop didn't start: {e}")),
        }
    }

    fn stop(&mut self) {
        let Some(r) = &self.running else {
            return;
        };
        let pid = r.pid;
        self.release_keys();
        self.client = None;
        self.active = false;
        self.dir = None;
        self.stopping = true;
        session::signal_group(pid, libc::SIGTERM);
    }

    fn take_pid(&mut self) -> Option<i32> {
        self.fresh.take()
    }

    fn exited(&mut self, pid: i32) -> bool {
        if self.running.as_ref().is_none_or(|r| r.pid != pid) {
            return false;
        }
        if !self.stopping && self.error.is_none() && self.client.is_none() {
            self.error = Some("The desktop ended as it started.".into());
        }
        self.running = None;
        self.client = None;
        self.dir = None;
        self.display = None;
        self.stopping = false;
        // labwc started each app in a session of its own; as our orphans
        // they are ours to end.
        session::signal_all(libc::SIGTERM);
        true
    }

    fn kill_rest(&mut self) {
        if let Some(r) = &self.running {
            session::signal_group(r.pid, libc::SIGKILL);
        }
        session::signal_all(libc::SIGKILL);
        self.sweep_cgroups();
    }

    fn launch(&mut self, app: &Entry) -> Result<(), String> {
        let (Some(paths), Some(display)) = (&self.paths, &self.display) else {
            return Err("The desktop isn't up.".into());
        };
        let mut cmd = command(paths, display, self.cgroups.as_ref(), app)?;
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("{} didn't start: {e}", app.label))
    }

    fn focus(&mut self, id: WindowId) {
        self.with_client(|c| c.activate(id));
    }

    fn close(&mut self, id: WindowId) {
        self.with_client(|c| c.close(id));
    }

    fn key(&mut self, code: u16, down: bool) {
        self.with_client(|c| c.key(code, down));
    }

    fn release_keys(&mut self) {
        self.with_client(|c| c.release_keys());
    }

    fn shift_held(&self) -> bool {
        self.client
            .as_ref()
            .is_some_and(|c| c.held_keys().iter().any(|&k| k == 42 || k == 54))
    }

    fn pointer_move(&mut self, dx: f64, dy: f64) {
        self.with_client(|c| c.pointer_move(dx, dy));
    }

    fn pointer_button(&mut self, button: u32, down: bool) {
        self.with_client(|c| c.pointer_button(button, down));
    }

    fn pointer_scroll(&mut self, notches: i32) {
        self.with_client(|c| c.pointer_scroll(false, notches));
    }

    fn set_power(&mut self, on: bool) {
        self.with_client(|c| c.set_power(on));
    }

    fn in_use(&self) -> bool {
        self.client.is_some() && self.active
    }

    fn lock(&mut self, locked: bool) {
        self.locked = locked;
        if locked {
            self.with_client(|c| c.release_keys().and_then(|_| c.lock()));
        } else {
            self.with_client(|c| c.unlock());
        }
    }

    fn fds(&self) -> Vec<RawFd> {
        let mut v = Vec::new();
        #[cfg(target_os = "linux")]
        if let Some(u) = &self.uevents {
            v.push(u.fd());
        }
        if let Some(d) = &self.dir {
            v.push(d.fd());
        }
        if let Some(c) = &self.client {
            v.push(c.fd());
        }
        v
    }

    fn ready(&mut self, fd: RawFd) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(u) = &self.uevents
            && u.fd() == fd
        {
            u.drain();
            let was = self.connected;
            self.connected = hdmi_connected(Path::new(DRM));
            return was != self.connected;
        }
        if let Some(d) = &self.dir
            && d.fd() == fd
        {
            d.changes();
            self.try_connect();
            return true;
        }
        if self.client.as_ref().is_some_and(|c| c.fd() == fd) {
            return self.flush();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_on_the_tv_get_no_display_or_uinput() {
        let d = std::env::temp_dir().join(format!("gh0st-desktop-dev-{}", std::process::id()));
        std::fs::create_dir_all(d.join("dri")).unwrap();
        for f in [
            "fb0",
            "fb1",
            "null",
            "dri/card0",
            "dri/card1",
            "dri/renderD128",
        ] {
            std::fs::write(d.join(f), "").unwrap();
        }
        // As on the device: names that point at nodes already masked.
        std::os::unix::fs::symlink("fb1", d.join("fb_lcd")).unwrap();
        std::os::unix::fs::symlink("card1", d.join("dri/cardputer-zero-internal")).unwrap();
        let got: Vec<String> = hidden_nodes(&d)
            .iter()
            .map(|p| p.strip_prefix(&d).unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(got, ["dri/card0", "dri/card1", "fb0", "fb1", "uinput"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn grants_default_to_everything_but_input() {
        let c = gh0st_core::config::Config::load(Path::new("/nonexistent/config.json"));
        let g = grants_for(&c, "foot");
        assert!(g.network && g.camera && g.mic && !g.input);
    }

    #[test]
    fn hdmi_is_connected_when_a_card0_hdmi_connector_says_so() {
        let d = std::env::temp_dir().join(format!("gh0st-desktop-drm-{}", std::process::id()));
        std::fs::create_dir_all(d.join("card0-HDMI-A-1")).unwrap();
        std::fs::create_dir_all(d.join("card1-SPI-1")).unwrap();
        std::fs::write(d.join("card1-SPI-1/status"), "connected\n").unwrap();
        std::fs::write(d.join("card0-HDMI-A-1/status"), "disconnected\n").unwrap();
        assert!(!hdmi_connected(&d));
        std::fs::write(d.join("card0-HDMI-A-1/status"), "connected\n").unwrap();
        assert!(hdmi_connected(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
