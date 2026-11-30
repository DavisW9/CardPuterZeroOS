# Panel driver

**Tear-free 50 fps on the CardputerZero's SPI panel, full-screen redraws included.**

A patched ST7789V driver that times every send against the panel's scan, a present ioctl that
locks gh0st's animations to the refresh, and overlays that apps can't draw over.

The image ships it in `gh0st-panel-modules`. On a stock card, install it by
hand:

```sh
cd os/kernel/panel-mipi-dbi-m && sudo ./install.sh   # on the device, then reboot
```

## Key improvements

| | M5 driver | This driver |
|---|---|---|
| Full-screen redraws | 40 fps, tearing | 50.8 fps, one frame per refresh |
| fbdev write to send | 50 ms | 6.6 ms |
| Frames of a 7-frame glide shown | 2 to 3 | 7 |
| Full-frame prep | 6.7 ms | 1.3 ms |

## How it works

### Sends timed against the scan

The panel scans its 320 lines in send order, one refresh every 19.76 ms (50.6 Hz). A send is safe
if it starts before the scan reaches its first line (lead), or late enough that the scan passes its
last line first (trail). Otherwise the driver sleeps until the trail time.

For a send to lines l1 to l2 that takes W on the wire, with blanking b, line time t and phase p
since blanking started:

- lead: p ≤ b + l1 × t − margin, and the write is faster per line than the scan
- trail: p ≥ b + (l2 + 1) × t − W + margin

A full frame can lead until 0.28 ms and trail from 2.5 ms. M5's driver doesn't use TE at all, so
its sends start anywhere in the refresh.

### TE tracking

The TE interrupt timestamps both edges while frames flow, and learns the period and blanking time
from them. It is unlazy, so a masked edge is never replayed. After 20 edges with no send it turns
itself off, so an idle panel takes no interrupts.

### Fast copy

Each damaged row is copied out of the write-combined GEM buffer with one `memcpy`, then swapped
and transposed in a single pass. M5's path loaded every pixel from uncached memory: 6.7 ms a frame.

### Present ioctl

`GH0ST_FBIO_PRESENT` (`_IO('F', 0xC0)`) returns once everything written to `/dev/fb_lcd` is on the
wire. gh0st calls it after each animation frame and draws the next one at once, so frames lock to
the refresh. M5's driver answers `ENOTTY`, and gh0st falls back to a 20 ms timer.

### Overlay ioctl

`GH0ST_FBIO_OVERLAY` (`_IOW('F', 0xC1, struct gh0st_fb_overlay)`) hands the driver an image to lay
over every send. The shell's banner and toasts go there, so an app drawing underneath never covers
them, and the app's buffer never holds them.

```c
struct gh0st_fb_overlay {
    __u32 slot;		/* 0 banner, 1 popup */
    __u32 flags;		/* 0 */
    __u16 x, y, w, h;	/* w or h 0 clears the slot */
    __u64 pixels;		/* w*h RGB565, row by row */
    __u64 mask;		/* w*h bytes, non-zero where it shows; 0 for all of it */
};
```

- Two slots, so a banner at the top and a toast at the bottom never merge into most of the screen.
  Each holds up to 16384 pixels.
- The driver keeps each slot swapped and transposed in send order. It lays them on after the copy
  and before the scan wait, so a send's size and its lead or trail choice don't change. With no
  overlay up it costs one branch.
- Setting or clearing a slot sends only its rows. A clear sends the app's own pixels again.
- The process that set them closing its last fd, a crash included, clears them.
- Errors: `EINVAL` for a bad slot, flags or rect, `E2BIG` past the cap, `EOPNOTSUPP` without native
  order. M5's driver answers `ENOTTY`, and gh0st draws them itself.
- A DRM client in front sends only through its own commits, so an overlay set or cleared over one
  shows or goes with its next frame. Stock apps draw through fbdev.

### Shorter fbdev delay

fbdev waits one jiffy (4 ms) after a write before it sends, not 50 ms. Stock apps get the faster
path without changes.

### Boot

`gh0st boot` runs as `fb_load.service`, through gh0st's drop-in. It shows the mark with a moving
bar until setup or the shell takes the panel.

- It finds the panel's fbdev and DRM nodes through sysfs, with inotify on `/dev`. udev's
  names for them (`/dev/fb_lcd`) come seconds later on a busy boot.
- It writes the first frame into fbdev, then opens and closes the DRM node once. The close makes
  the kernel restore fbdev's mode, which turns the pipe on, so the first send is the splash. No
  other logo shows.
- systemd hears ready once that frame is on the glass, or at 20 s with no panel. Setup and the
  shell's session (`user@1000.service`) start after it.
- After that it redraws only the bar, 25 frames a second. Each frame waits for the present ioctl
  before it lets go of the lock.

**Handoff.** Every `Framebuffer::open` holds a shared `flock` on the device. The splash takes it
alone for each frame and shares it again after the present. A drawer's open waits out at most one
frame, so its first write lands after the splash's last. The splash stops when:

- its next frame finds the lock held;
- inotify reports another open of `/dev/fb_lcd`;
- SIGTERM;
- 60 s pass. The bar then rests empty.

Its last frame stays on the glass until the drawer's first full write. The unit stays active once
it exits, so it runs once a boot. If `gh0st boot` crashes, the unit runs `fb_load` once so the
panel still turns on.

## Reference

### Module parameters

In `/sys/module/panel_mipi_dbi_m/parameters/`.

| Parameter | Default | Live | What it does |
|---|---|---|---|
| `te` | Y | yes | Time sends against the scan. N sends at once. |
| `te_margin_us` | 300 | yes | Margin around the scan. |
| `te_idle_edges` | 20 | yes | Edges without a send before the TE interrupt turns off. |
| `te_vblank_high` | Y | yes | TE is high during blanking. |
| `te_timeout_ms` | 50 | yes | Longest wait for a TE edge. |
| `native_order` | Y | no | Send along the panel's scan lines. |
| `madctl_native` | 0x90 | no | MADCTL with `native_order`. |
| `frctrl` | 0x15 | no | ST7789 FRCTRL2. 0x15 is 50.6 Hz. |
| `fbdev_delay` | 1 | no | Jiffies before fbdev sends. 0 keeps the kernel's 50 ms. |

### Stats

`/sys/bus/spi/devices/spi0.0/te_stats` shows `te_on`, the period and blanking time, the wire speed,
how many sends led, trailed or slept, and the phase of the last send.

### Testing

```sh
GH0ST_HOST=pi@<device> scripts/tear-test.sh 10   # scrolling stripes; a tear is a vertical seam
GH0ST_HOST=pi@<device> scripts/tear-test.sh 10 4 overlay2   # with a banner and a toast on top
```

It prints the frame rate and how many sends led, trailed or slept, from `te_stats`. On the
CardputerZero both runs give 48 to 50 fps, with about one send in 50 asleep.

### Uninstall

```sh
sudo ./install.sh uninstall   # M5's driver back, then reboot
```
