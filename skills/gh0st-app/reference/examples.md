# Two real Store apps

Both are big Python apps from M5's Store, for radio and network work.
They need privileges for some of it. One gets them the right way, one
doesn't. Versions read: Quartermaster 1.3.2, RaspyJack 0.1.4.

## Quartermaster: mostly right

A wardriver: Wi-Fi, Bluetooth, aircraft and LoRa logs.
Source: https://github.com/valleytechsolutions/Quartermaster

What it does right:

- **No root in the app.** The launcher is
  `exec python3 -m quartermaster`. Monitor mode and USB resets go to a
  helper, `quartermaster-radio.service`.
- **The helper is small and locked down.** Socket activated, so it runs
  only when the app asks. `DynamicUser=yes`, only `CAP_NET_ADMIN` and
  `CAP_NET_RAW`, `ProtectSystem=strict`, no IP access, and a long list of
  other systemd protections. Its socket is
  `/run/quartermaster/radio.sock`, open to the group
  `quartermaster-radio`.
- **Screen from the environment.** It opens
  `$APPLAUNCH_LINUX_FBDEV_DEVICE` and reads size and stride from the
  driver.
- **No grab.** It reads every keyboard it can open and never grabs one.
  In the sandbox it can open only the app's own keyboard, which is right.
- **Clean exit.** SIGTERM, SIGINT and SIGHUP stop the main loop, and it
  stops its child processes with SIGTERM, then SIGKILL.
- **Files in home.** Settings in `~/.config/quartermaster/`.
- **Gh0st-aware dependencies.** `firmware-realtek | gh0st-wifi` lets
  Gh0st's Wi-Fi firmware package stand in for Debian's.
- **Ships its units in the `.deb`**, under `/usr/lib/systemd/system/`, so
  apt removes them. `prerm` disables them.

What could be better:

- It falls back to `/dev/fb0` when the variable is unset. `/dev/fb_lcd`
  is the safer fallback.
- It finds keyboards from `/proc/bus/input/devices`, not from
  `$LV_LINUX_KEYBOARD_DEVICE`. It works because it skips nodes it can't
  open, but the variable is simpler.
- `postinst` adds every user to many groups (`video`, `input`, `netdev`
  and more). Ask only for the groups the app uses. Every app the user runs
  shares those groups.

## RaspyJack: needs changes for Gh0st

A pentest toolkit with many payloads.
Source: https://github.com/7h30th3r0n3/RaspyJack

What breaks, and the fix:

| What it does | Why it fails or hurts | Fix |
|---|---|---|
| Launcher runs `exec sudo python3 raspyjack.py` | `sudo` fails in the sandbox, and Gh0st gives no app root. The app quits at once | Run the UI as the user. Move raw sockets, monitor mode and iptables into a helper service with a fixed command list (`packaging.md`) |
| `postinst` writes `raspyjack-device.service` and `raspyjack-webui.service` into `/etc/systemd/system`, as root, enabled at boot | Two root servers run all day, outside any sandbox, and apt never removes them | Ship units in the `.deb`. Run them as a dynamic user with only the capabilities needed. Start them when the app opens, or by socket |
| `postinst` makes a 4 GB swap file and adds it to `/etc/fstab` | Changes the whole system and uses 4 GB of the user's card | Never. Use less memory, or tell the user |
| `postinst` runs `pip install --break-system-packages` | Downloads code at install, can break Debian's Python | Depend on Debian packages, or vendor the library in the app folder |
| `postinst` downloads a font with `wget` | Install fails offline. Unchecked download as root | Ship the font in the `.deb`, or depend on `fonts-font-awesome` (already listed) |
| `postinst` masks `apache2` | Changes another package's service | Don't. Pick a port that is free |
| Symlink `/root/Raspyjack`, paths hardcoded there | The user can't read `/root`. Data in a system folder | Data in `~/.local/share/raspyjack`, paths from `$HOME` |
| Payloads open `/dev/fb1` or `/dev/fb0` | The number differs between setups | `$LV_LINUX_FBDEV_DEVICE`, then `/dev/fb_lcd` |
| Payloads call `kbd.grab()` | Takes Esc held, Tab held and Fn+K away from the OS | Never grab |
| Finds the keyboard by the name `tca8418` in `/sys/class/input`, else `/dev/input/event3` | In the sandbox that node doesn't exist: only the app's own keyboard does | Open `$LV_LINUX_KEYBOARD_DEVICE` first |

The lesson: an app that needs privileges keeps them in a small service
that does one job. The app itself is a normal user program.
