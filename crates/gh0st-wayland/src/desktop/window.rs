//! Our own windows on the session: an xdg-shell toplevel of a fixed size,
//! drawn from shared memory in two buffers, and the keys the seat sends it
//! while it has focus. The Desktop shows a panel app in one.

use super::{Change, Client, Kind};
use crate::wire::{Args, Message, Writer};
use crate::{Error, Result};
use std::os::fd::{AsRawFd, OwnedFd};

pub(super) const COMPOSITOR: &str = "wl_compositor";
pub(super) const SHM: &str = "wl_shm";
pub(super) const WM_BASE: &str = "xdg_wm_base";
pub(super) const DECORATION: &str = "zxdg_decoration_manager_v1";
/// zxdg_toplevel_decoration_v1's server_side mode.
const SERVER_SIDE: u32 = 2;

/// XRGB8888, which every compositor takes.
const XRGB8888: u32 = 1;

/// A window of ours: its xdg_toplevel's id.
pub type SurfaceId = u32;

pub(super) struct Shell {
    pub compositor: u32,
    pub shm: u32,
    pub wm_base: u32,
    /// Title bars drawn by the compositor, as for every other window.
    pub decoration: Option<u32>,
}

pub(super) struct Win {
    pub toplevel: u32,
    pub decoration: Option<u32>,
    pub xdg_surface: u32,
    pub surface: u32,
    pub pool: u32,
    pub buffers: [u32; 2],
    pub busy: [bool; 2],
    /// Which buffer the next frame goes into.
    pub next: usize,
    pub w: u32,
    pub h: u32,
    pub map: Map,
    /// Acked its first configure: it may be drawn.
    pub ready: bool,
}

/// Both buffers, mapped in one shared file.
pub(super) struct Map {
    ptr: *mut u32,
    len_px: usize,
    _fd: OwnedFd,
}

impl Map {
    fn new(fd: OwnedFd, len_px: usize) -> Result<Map> {
        // SAFETY: mapping a file we sized to len_px * 4 bytes, shared, for
        // our own reads and writes; unmapped in Drop.
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len_px * 4,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Map {
            ptr: ptr.cast(),
            len_px,
            _fd: fd,
        })
    }

    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the mapping holds len_px u32s and lives as long as self.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len_px) }
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        // SAFETY: unmapping what new mapped, once.
        unsafe { libc::munmap(self.ptr.cast(), self.len_px * 4) };
    }
}

/// A shared-memory file of `bytes`, zeroed.
fn shm_file(bytes: usize) -> std::io::Result<OwnedFd> {
    let fd = crate::conn::sealed_file(&[])?;
    // SAFETY: ftruncate on a file we own.
    if unsafe { libc::ftruncate(fd.as_raw_fd(), bytes as libc::off_t) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(fd)
}

impl Client {
    /// Whether the session lets us make windows.
    pub fn can_make_windows(&self) -> bool {
        self.shell.is_some()
    }

    /// Opens a window of `w` by `h` pixels. It may be drawn once
    /// `Change::WindowReady` says so.
    pub fn open_window(&mut self, title: &str, app_id: &str, w: u32, h: u32) -> Result<SurfaceId> {
        let sh = self.shell.as_ref().ok_or(Error::Missing(WM_BASE))?;
        let (compositor, shm, wm_base, deco) = (sh.compositor, sh.shm, sh.wm_base, sh.decoration);
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return Err(Error::Invalid("window size"));
        }
        self.ensure_keyboard()?;
        let surface = self.new_id(Kind::Plain);
        self.send(Writer::new(compositor, 0).uint(surface))?;
        let xdg_surface = self.new_id(Kind::XdgSurface);
        self.send(Writer::new(wm_base, 2).uint(xdg_surface).uint(surface))?;
        let toplevel = self.new_id(Kind::Toplevel);
        self.send(Writer::new(xdg_surface, 1).uint(toplevel))?;
        // Before the first commit, as the protocol asks.
        let decoration = match deco {
            Some(m) => {
                let d = self.new_id(Kind::Plain);
                self.send(Writer::new(m, 1).uint(d).uint(toplevel))?;
                self.send(Writer::new(d, 1).uint(SERVER_SIDE))?;
                Some(d)
            }
            None => None,
        };
        self.send(Writer::new(toplevel, 2).string(title))?;
        self.send(Writer::new(toplevel, 3).string(app_id))?;
        // A fixed size: the picture is an app's screen, scaled whole.
        self.send(Writer::new(toplevel, 7).int(w as i32).int(h as i32))?;
        self.send(Writer::new(toplevel, 8).int(w as i32).int(h as i32))?;
        self.send(Writer::new(surface, 6))?;

        let frame = (w * h) as usize;
        let fd = shm_file(frame * 4 * 2)?;
        let theirs = fd.try_clone()?;
        let map = Map::new(fd, frame * 2)?;
        let pool = self.new_id(Kind::Plain);
        let msg = Writer::new(shm, 0)
            .uint(pool)
            .int((frame * 4 * 2) as i32)
            .finish()?;
        self.conn.queue_with_fd(msg, theirs);
        let mut buffers = [0; 2];
        for (i, b) in buffers.iter_mut().enumerate() {
            *b = self.new_id(Kind::Buffer);
            self.send(
                Writer::new(pool, 0)
                    .uint(*b)
                    .int((i * frame * 4) as i32)
                    .int(w as i32)
                    .int(h as i32)
                    .int((w * 4) as i32)
                    .uint(XRGB8888),
            )?;
        }
        self.windows_ours.push(Win {
            toplevel,
            decoration,
            xdg_surface,
            surface,
            pool,
            buffers,
            busy: [false; 2],
            next: 0,
            w,
            h,
            map,
            ready: false,
        });
        Ok(toplevel)
    }

    /// The pixels of the window's next frame, XRGB8888, row by row, or
    /// None while it isn't ready or both buffers are with the compositor.
    /// Draw the whole frame: the buffer holds an older one.
    pub fn window_frame(&mut self, id: SurfaceId) -> Option<&mut [u32]> {
        let w = self.windows_ours.iter_mut().find(|w| w.toplevel == id)?;
        if !w.ready || w.busy[w.next] {
            return None;
        }
        let frame = (w.w * w.h) as usize;
        let start = w.next * frame;
        Some(&mut w.map.pixels()[start..start + frame])
    }

    /// Shows the frame drawn since `window_frame`; `rows` is what changed.
    pub fn present(&mut self, id: SurfaceId, rows: std::ops::Range<u32>) -> Result<()> {
        let Some(w) = self.windows_ours.iter_mut().find(|w| w.toplevel == id) else {
            return Ok(());
        };
        if !w.ready || w.busy[w.next] {
            return Ok(());
        }
        let (surface, buffer, width) = (w.surface, w.buffers[w.next], w.w);
        let y0 = rows.start.min(w.h);
        let y1 = rows.end.clamp(y0, w.h);
        w.busy[w.next] = true;
        w.next ^= 1;
        self.send(Writer::new(surface, 1).uint(buffer).int(0).int(0))?;
        self.send(
            Writer::new(surface, 9)
                .int(0)
                .int(y0 as i32)
                .int(width as i32)
                .int((y1 - y0) as i32),
        )?;
        self.send(Writer::new(surface, 6))
    }

    /// Closes a window of ours.
    pub fn close_window(&mut self, id: SurfaceId) -> Result<()> {
        let Some(i) = self.windows_ours.iter().position(|w| w.toplevel == id) else {
            return Ok(());
        };
        let w = self.windows_ours.remove(i);
        if let Some(d) = w.decoration {
            self.send(Writer::new(d, 0))?;
            self.objects.remove(&d);
        }
        for obj in [w.toplevel, w.xdg_surface, w.buffers[0], w.buffers[1]] {
            self.send(Writer::new(obj, 0))?;
            self.objects.remove(&obj);
        }
        self.send(Writer::new(w.pool, 1))?;
        self.send(Writer::new(w.surface, 0))?;
        self.objects.remove(&w.pool);
        self.objects.remove(&w.surface);
        Ok(())
    }

    /// The seat's keyboard, for keys into our windows. Bound once.
    fn ensure_keyboard(&mut self) -> Result<()> {
        if self.seat_keyboard.is_some() {
            return Ok(());
        }
        let seat = self.seat.ok_or(Error::Missing(super::SEAT))?;
        let k = self.new_id(Kind::SeatKeyboard);
        self.send(Writer::new(seat, 1).uint(k))?;
        self.seat_keyboard = Some(k);
        Ok(())
    }

    fn window_of_surface(&self, surface: u32) -> Option<SurfaceId> {
        self.windows_ours
            .iter()
            .find(|w| w.surface == surface)
            .map(|w| w.toplevel)
    }

    /// Events for our windows and their keyboard.
    pub(super) fn window_event(&mut self, kind: Kind, m: &Message) -> Result<Option<Change>> {
        let mut a = Args::new(&m.body);
        match (kind, m.opcode) {
            (Kind::WmBase, 0) => {
                let serial = a.uint()?;
                let wm = m.object;
                self.send(Writer::new(wm, 3).uint(serial))?;
                Ok(None)
            }
            (Kind::XdgSurface, 0) => {
                let serial = a.uint()?;
                self.send(Writer::new(m.object, 4).uint(serial))?;
                let w = self
                    .windows_ours
                    .iter_mut()
                    .find(|w| w.xdg_surface == m.object);
                match w {
                    Some(w) if !w.ready => {
                        w.ready = true;
                        Ok(Some(Change::WindowReady(w.toplevel)))
                    }
                    _ => Ok(None),
                }
            }
            (Kind::Toplevel, 1) => Ok(Some(Change::WindowClosed(m.object))),
            (Kind::Buffer, 0) => {
                for w in &mut self.windows_ours {
                    if let Some(i) = w.buffers.iter().position(|&b| b == m.object) {
                        w.busy[i] = false;
                        return Ok(Some(Change::WindowFree(w.toplevel)));
                    }
                }
                Ok(None)
            }
            (Kind::SeatKeyboard, 1) => {
                a.uint()?;
                let surface = a.uint()?;
                Ok(self
                    .window_of_surface(surface)
                    .map(|w| Change::WindowFocus(w, true)))
            }
            (Kind::SeatKeyboard, 2) => {
                a.uint()?;
                let surface = a.uint()?;
                Ok(self
                    .window_of_surface(surface)
                    .map(|w| Change::WindowFocus(w, false)))
            }
            (Kind::SeatKeyboard, 3) => {
                a.uint()?;
                a.uint()?;
                let code = a.uint()?;
                let down = a.uint()? == 1;
                // Keys go to the window with focus; enter told us which.
                Ok(Some(Change::WindowKey(
                    code.min(u16::MAX as u32) as u16,
                    down,
                )))
            }
            _ => Ok(None),
        }
    }
}
