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
over every send. The shell's banner, an app's top bar and toasts go there, so an app drawing underneath never covers
them, and the app's buffer never holds them. The shell's mouse cursor goes there too, over the app
and the bar, so moving it draws nothing.

```c
struct gh0st_fb_overlay {
    __u32 slot;		/* 0 banner or an app's top bar, 1 popup, 2 cursor */
    __u32 flags;		/* 0 */
    __u16 x, y, w, h;	/* w or h 0 clears the slot */
    __u64 pixels;		/* w*h RGB565, row by row */
    __u64 mask;		/* w*h bytes, non-zero where it shows; 0 for all of it */
};
```

- Three slots. The banner and the popup are apart, so a banner at the top and a toast at the bottom
  never merge into most of the screen. Slot 2, the cursor, is laid on last, over the other two.
- Slots 0 and 1 hold up to 16384 pixels each, slot 2 up to 1024 (32 by 32). The cursor is 8 by 13.
- The driver keeps each slot swapped and transposed in send order. It lays them on after the copy
  and before the scan wait, so a send's size and its lead or trail choice don't change. With no
  overlay up it costs one branch.
- Setting or clearing a slot sends only its rect. A clear sends the app's own pixels again.
- A move sends the old rect and the new one. Near each other, as a cursor's paced moves mostly are,
  they go as one rect around both. Once that rect is more than twice their size, they go as two
  sends in the same update, so a cursor crossing the screen sends two 8 by 13 rects, not the span
  between them. Two far moves before the first is sent fall back to one rect around them.
- The shell sets all three. A slot belongs to the process that set it, and its close, a crash
  included, clears that slot and no other. The driver's fb hooks get no file, so a slot is a
  process's, not one fd's. No app sets slot 2: the shell alone draws the cursor
  (`crates/gh0st-shell/src/mouse.rs`). At start it clears all three, and the clear of slot 2 is
  its probe: `EINVAL` means an old module, and then no cursor shows, so only a touchscreen
  works. A move goes at most once a panel refresh (20 ms), with a deadline only while one waits;
  a key press clears the slot, and so do the dark and the bye screen.
- Errors: `EINVAL` for a bad slot, flags or rect, `E2BIG` past the cap, `EOPNOTSUPP` without native
  order. M5's driver answers `ENOTTY`, and gh0st draws them itself. A driver from before slot 2
  answers `EINVAL` for it, and slots 0 and 1 work as before.
- A DRM client in front sends only through its own commits, so an overlay set or cleared over one
  shows or goes with its next frame. Stock apps draw through fbdev.

### Shorter fbdev delay

fbdev waits one jiffy (4 ms) after a write before it sends, not 50 ms. Stock apps get the faster
path without changes.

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
