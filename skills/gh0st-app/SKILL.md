---
name: gh0st-app
description: Build, port or review an app for the M5Stack CardputerZero that runs on stock firmware and on Gh0st OS. Use for APPLaunch apps, M5 Store apps, .desktop files, framebuffer drawing, evdev keys, .deb packaging, root helpers, and fixing an app that fails to start or misbehaves under Gh0st OS.
---

# Apps for the CardputerZero and Gh0st OS

Gh0st OS is a lean OS for the M5Stack CardputerZero. It keeps the stock
app contract, so a stock app runs on it. It also runs every app in a
sandbox, gives no app root, and shares one keyboard between apps. An app
that follows the rules below works on both.

The device: 320x170 RGB565 screen, a small keyboard, 4 slow cores, 512 MB
of RAM, a battery. Debian 13 (trixie), arm64, Python 3.13.

## Use this skill

- **Claude Code:** copy this folder to `.claude/skills/gh0st-app/` in your
  app's repo, or to `~/.claude/skills/gh0st-app/` for every project.
- **Other AI agents:** copy the folder into your repo and add this line to
  `AGENTS.md` (or your agent's rules file): "Before you work on the app,
  read `skills/gh0st-app/SKILL.md` and follow it."
- **People:** read on. The reference files have the details.

## The rules

Each rule says why. Break one and the app fails on Gh0st, or hurts the
device.

1. **Put the `.desktop` file in `/usr/share/APPLaunch/applications`.**
   That is where the launcher looks for apps. `/usr/share/gh0st/` is the
   OS's own: never install there.
2. **`Exec` starts with an absolute path, or with `python3`, `sh` or
   `bash`.** No `sudo`. None of `| & ; < > $ \` or backticks. The launcher
   hides an entry that breaks this. Give it an `Icon=` too: stock hides an
   entry without one.
3. **Find the screen from the environment.** Open `$LV_LINUX_FBDEV_DEVICE`,
   or `/dev/fb_lcd` if it is unset. Ask the driver for the size and the row
   stride (`FBIOGET_VSCREENINFO`, `FBIOGET_FSCREENINFO`). The fb number
   changes between boots and setups, and a TV gives other sizes.
4. **Find the keyboard from the environment.** Open
   `$LV_LINUX_KEYBOARD_DEVICE`, or `/dev/input/cardputer-zero-internal`.
   Never pick `/dev/input/eventN` by number or by name. In the sandbox that
   path is your app's own keyboard, and it is the only input device there.
5. **Never grab the keyboard** (`EVIOCGRAB`). The OS needs to see Esc held,
   Tab held and Fn+K. A grab takes away the user's way out.
6. **Leave the OS keys alone.** Esc held 3 s closes your app. Tab held 3 s
   locks the device. Fn+K goes home. Don't make a long Esc or Tab press do
   anything in your app.
7. **Exit within 3 s of SIGTERM.** Save your state, then exit. After 3 s
   the OS kills the whole process group with SIGKILL. A child left running
   keeps your app "open", so stop your children too.
8. **Never need root.** Gh0st gives no app root: `sudo` fails in the
   sandbox. If you need a privilege (raw sockets, monitor mode, a reset),
   ship a small system service that does only that job and talks over a
   socket. `reference/packaging.md` has one to copy.
9. **Write only in your home folder.** Use `~/.local/share/<app>` for
   data and `~/.config/<app>` for settings. The working directory is
   `/usr/share/APPLaunch`, which you can't write: use absolute paths.
10. **Keep install scripts small.** Your `postinst` runs as root on the
    user's device. No swap files, no `fstab` edits, no `pip install`, no
    downloads, no masking other services, no edits to files you don't own.
    Put what you need in `Depends:`.
11. **Ask only for what you use.** Add `X-Gh0st-Permissions=` to the
    `.desktop` file with any of `network`, `camera`, `mic`, `keyboard`.
    `keyboard` (every input device, mice and gamepads too) makes Gh0st ask
    the user first. The rest are on unless the user turns them off.
12. **Sleep when idle.** Wait in `select`/`poll` on your keyboard and your
    other files. Redraw only when something changes. No busy loops, no
    timers that tick for nothing. The panel is on SPI and the device runs
    on a battery.

## Steps

1. Copy `starter/` and rename `hello-zero` to your app's name in every
   file (`DEBIAN/control`, the `.desktop` file, `APP_ID` in `app.py`).
   Don't start the name with `gh0st`: those names are the OS's.
2. Test the drawing on a PC: `python3 app.py --fb /tmp/f.raw --size 320x170 --once`
   writes one frame as raw RGB565.
3. Build: `./build-deb.sh` (needs `dpkg-deb`).
4. On the device: `sudo apt install ./your-app_0.1.0_all.deb`, then open
   it from the home screen. Check the list below.
5. Submit the `.deb` to M5's Store as its guide says. Gh0st's Store lists
   every app in M5's catalog.

The starter is Python with Pillow. Any language works if it follows the
rules. For an app in Rust with the full Gh0st look, use SDK v1, the
`gh0st-app` crate. The guide is
[docs/sdk.md](https://github.com/therezor/CardPuterZeroOS/blob/main/docs/sdk.md),
and the dependency is:

```toml
gh0st-app = { git = "https://github.com/therezor/CardPuterZeroOS", branch = "sdk-v1" }
```

Add `X-Gh0st-SDK=1` to its `.desktop` file.

## Before you ship

- [ ] Opens from the home screen on stock and on Gh0st OS.
- [ ] Keys work. Fn+K goes home, and the app comes back drawn whole.
- [ ] Esc held 3 s closes it, with no process left behind (`ps -ef`).
- [ ] No `sudo`, `pkexec` or `/root` anywhere in the app.
- [ ] No `/dev/fb0`, `/dev/fb1` or `/dev/input/eventN` hardcoded.
- [ ] No `EVIOCGRAB` (Python: no `.grab()`).
- [ ] Writes only under `$HOME`.
- [ ] `postinst` does only what `reference/packaging.md` allows.
- [ ] Idle at 0% CPU: `top` shows it at 0.0 while you don't type.
- [ ] Every dependency is in `Depends:` and in Debian trixie arm64.
- [ ] Screenshots for the Store are 320x170 PNGs under 2 MB.

## More

- `reference/contract.md`: what the launcher gives your app. The
  `.desktop` keys, the environment, the screen, keys, pausing, closing, the
  sandbox, notifications.
- `reference/link.md`: the optional Gh0st shell link. Toasts, keeping the
  screen on, and pausing well. Any language can use it.
- `reference/packaging.md`: the `.deb`, install scripts, the root helper
  pattern, and the Store's checks.
- `reference/examples.md`: two real Store apps. What one does right, and
  what the other must change.
