//! The shell draws an app's top bar: the real shell under `--sim`, whose
//! frames compose overlays as gh0st's panel driver does, and a fake app
//! that speaks link version 4.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A linked app of version 4. It logs every message, answers `pause`, and
/// follows `$SIM_DIR/<name>.plan`: `wait <ms>`, `on <verb>`, `send <fields>`
/// (tab-separated) and `exit`.
const APP: &str = r#"#!/usr/bin/env python3
import os, select, socket, sys, time
d = os.environ["SIM_DIR"]
me = os.path.basename(sys.argv[0])
def log(*a):
    with open(d + "/log", "a") as f:
        f.write(" ".join((me,) + a) + "\n")
log("argv", *sys.argv[1:])
s = socket.socket(fileno=int(os.environ["GH0ST_SHELL_FD"]))
def send(*f):
    s.send("\t".join(f).encode())
send("hello", "4")
got = []
def pump(t):
    r, _, _ = select.select([s], [], [], t)
    if not r:
        return
    m = s.recv(8192)
    if not m:
        sys.exit(0)
    f = m.decode("utf-8", "replace").split("\t")
    if f[0] == "pause":
        send("paused")
    log("got", *f)
    got.append(f[0])
for line in open(d + "/" + me + ".plan").read().splitlines():
    verb, _, rest = line.partition(" ")
    if verb == "wait":
        end = time.monotonic() + int(rest) / 1000
        while time.monotonic() < end:
            pump(end - time.monotonic())
    elif verb == "on":
        while rest not in got:
            pump(None)
        got.remove(rest)
    elif verb == "send":
        send(*rest.split("\t"))
    elif verb == "exit":
        sys.exit(0)
while True:
    pump(None)
"#;

struct Sim {
    dir: PathBuf,
}

impl Sim {
    fn new(name: &str) -> Sim {
        let dir = std::env::temp_dir().join(format!("gh0st-bar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = dir.join("home/.config/cardputerzero");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(
            config.join("config.json"),
            "{\"gh0st\": {\"lock\": {\"password\": false}}}",
        )
        .unwrap();
        for d in ["frames", "ours", "stock", "icons", "files"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        Sim { dir }
    }

    /// An app `name` with an `Exec` tail and extra `.desktop` lines.
    fn app(&self, name: &str, label: &str, args: &str, extra: &str, plan: &[String]) {
        let exe = self.dir.join(name);
        std::fs::write(&exe, APP).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(
            self.dir.join("ours").join(format!("{name}.desktop")),
            format!(
                "[Desktop Entry]\nType=Application\nName={label}\nExec={} {args}\n{extra}",
                exe.display()
            ),
        )
        .unwrap();
        std::fs::write(self.dir.join(format!("{name}.plan")), plan.join("\n")).unwrap();
    }

    /// Runs the shell over `keys`; returns the apps' log and the shell's.
    fn run(&self, keys: &str) -> (String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_gh0st"))
            .args(["shell", "--sim"])
            .arg(self.dir.join("frames"))
            .env("HOME", self.dir.join("home"))
            .env("XDG_CONFIG_HOME", self.dir.join("home/.config"))
            .env("GH0ST_APPS_OURS", self.dir.join("ours"))
            .env("GH0ST_APPS_STOCK", self.dir.join("stock"))
            .env("GH0ST_ICON_ROOT", self.dir.join("icons"))
            .env("GH0ST_LOG", "debug")
            .env("SIM_DIR", &self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        {
            use std::io::Write;
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(keys.as_bytes()).unwrap();
        }
        let out = child.wait_with_output().unwrap();
        let log = std::fs::read_to_string(self.dir.join("log")).unwrap_or_default();
        (log, String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_shell_offers_the_bar_and_lays_it_over_the_app() {
    let s = Sim::new("rec");
    s.app(
        "rec",
        "Voice",
        "",
        "",
        &[
            "wait 300".into(),
            "send bar\t1\tmic\tVoice\t\tREC\tcritical\t0\t0".into(),
            "wait 500".into(),
            "send bar\t0".into(),
            "wait 500".into(),
            "exit".into(),
        ],
    );
    let (log, shell) = s.run("wait 600\nenter\nwait 2500\n");
    assert!(
        log.contains("rec got hello\t4\tbar") || log.contains("rec got hello 4 bar"),
        "{log}"
    );
    assert!(shell.contains("app bar held by the driver"), "{shell}");
}
