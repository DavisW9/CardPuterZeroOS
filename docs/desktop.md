# Desktop

`gh0st-desktop` puts a window desktop on the HDMI port. It is a package of
its own, not in the image: `sudo apt install gh0st-desktop`. Nothing of it
runs until the desktop opens, and closing it ends everything it started.

## What runs

- **labwc**, a stacking Wayland compositor, on DRM card0 (vc4, HDMI). The
  panel is card1 and stays the device's.
- **pixman**, labwc's CPU renderer. GL in the compositor costs about 50 MB
  more and needs one 16 MB contiguous block of CMA for vc4's binner, which
  the 64 MB pool can't promise while page cache sits in it. Apps then get
  only software GL.
- **libseat's noop backend**, so no seat daemon runs. The device user is in
  `video`, `render` and `input`. `99-cardputer-zero-keyboard.rules` puts the
  built-in keyboard and the panel on `seat-cardputer-zero`, so labwc never
  takes either.
- **swaybg** for the wallpaper, **wlr-randr** for the mode, and Xwayland
  only while an X11 app is open.

## The look

The desktop takes the device's palette (`gh0st.palette`) and wallpaper
(`gh0st.wallpaper`) at each start. `gh0st-desktop session` writes:

| What | Where | From |
|---|---|---|
| labwc's theme | `$XDG_RUNTIME_DIR/gh0st-desktop/share/themes/Gh0st/labwc/` | title bars on `surface`, the focused window ringed in `accent`, menus and the window switcher as the device's rows |
| Title bar buttons | the same folder | the device's Lucide icons; close turns `critical` under the pointer |
| GTK 3 | `share/themes/Gh0st/gtk-3.0/gtk.css` | Adwaita, dark or light by `bg`, with the palette over grounds, text, selection, focus and "on" states |
| Editors | `share/gtksourceview-4/styles/gh0st.xml` | the Text app's syntax colours |
| foot | `etc/foot/foot.ini` | the palette's ANSI colours |
| Wallpaper | `~/.cache/gh0st-desktop/wallpaper.png` | the built-in picture drawn at the desktop's size; the user's own picture as picked |

`XDG_DATA_DIRS` and `XDG_CONFIG_DIRS` put these folders first, so the
user's own files in `~/.config` still win. GTK on Wayland reads
`org/gnome/desktop/interface` from GSettings; the session keeps GSettings
in `~/.config/glib-2.0/settings/keyfile` (no dconf daemon) and sets the
theme, fonts, cursor, no blinking caret and no animations there at each
start. Mousepad's scheme starts as `gh0st` and stays what the user picks.

Inter and JetBrains Mono come with the package, in
`/usr/share/fonts/truetype/gh0st/`.

## Keys and pointer

Alt does what Super would on a computer, since the device has no Super key.

| Keys | Does |
|---|---|
| Alt+Tab, Alt+Shift+Tab | next and previous window |
| Alt+Space | the app menu |
| Alt+Return | a terminal |
| Alt+F4 | close the window |
| Alt+Up | maximize or restore |
| Alt+Down | minimize |
| Alt+Left, Alt+Right | fill the left or right half |

Super does the same on a plugged-in keyboard. With a mouse, the title bar
buttons minimize, maximize and close, a right click on the background
opens the app menu, and a double click on a title maximizes.

## The window list

The Desktop app sees labwc's windows through `gh0st-wayland`, our own
client, with no libwayland. It binds `zwlr_foreign_toplevel_manager_v1`
(version 3) for each window's title, app id and state, and to focus,
close, minimize and maximize it; `wl_seat` to focus; and
`zwlr_output_power_manager_v1` to turn the display off and on. Nothing it
binds sends file descriptors; any that come are closed.

The connection stays open for the session. libwayland drops a client as
soon as it hangs up, without reading what it sent, so a one-shot client
must round-trip before it exits. `examples/windows.rs` does:

```sh
cargo build --release --target aarch64-unknown-linux-musl -p gh0st-wayland --example windows
windows                       # list
windows watch                 # print changes as they come
windows focus|close|min|max|restore ID
windows power off|on
```

## The apps

The package brings foot, PCManFM, NetSurf, Mousepad, AbiWord, Gnumeric,
zathura, imv and mpv. The app menu lists those installed. mpv plays H.264
on the VPU (`--hwdec=v4l2m2m-copy`) and draws through shared memory.

## Size

At 720p, measured on the board:

| Open | PSS |
|---|---|
| labwc and foot | 37 MB |
| NetSurf on a Wikipedia page | 106 MB |
| AbiWord | 53 MB |
| Mousepad, Gnumeric, zathura | 24 to 27 MB each |
| PCManFM | 15 MB |

With labwc, foot, AbiWord and NetSurf open, 122 MB stays available. At
idle the session takes no CPU and no wakeups. mpv at 720p30 takes 70 MB
and about 1.8 cores.

`gh0st.desktop.mode` picks the mode: `1280x720` (the default),
`1920x1080`, or `auto` for the display's own.
