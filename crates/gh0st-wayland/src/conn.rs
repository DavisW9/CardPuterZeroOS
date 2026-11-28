//! The socket: non-blocking, read into a buffer whole messages are split
//! from, written from a queue. The caller polls `fd()`, for writing too
//! while `wants_write()`.

use crate::wire::{self, Message};
use crate::{Error, Result};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

/// Unread bytes past this mean a peer flooding us faster than we can use.
const MAX_BUFFERED: usize = 1 << 20;
const READ_CHUNK: usize = 4096;

pub struct Conn {
    fd: OwnedFd,
    rbuf: Vec<u8>,
    wbuf: Vec<u8>,
    /// The peer hung up after what is in `rbuf`.
    eof: bool,
}

/// `$WAYLAND_DISPLAY`, under `$XDG_RUNTIME_DIR` unless it is a path.
pub fn socket_path() -> Option<PathBuf> {
    let name = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
    let name = PathBuf::from(name);
    if name.is_absolute() {
        return Some(name);
    }
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(Path::new(&dir).join(name))
}

impl Conn {
    pub fn connect(path: &Path) -> Result<Conn> {
        let s = UnixStream::connect(path)?;
        Conn::from_fd(s.into())
    }

    pub fn from_fd(fd: OwnedFd) -> Result<Conn> {
        set_nonblock_cloexec(fd.as_raw_fd())?;
        Ok(Conn {
            fd,
            rbuf: Vec::new(),
            wbuf: Vec::new(),
            eof: false,
        })
    }

    pub fn fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }

    pub fn queue(&mut self, msg: Vec<u8>) {
        self.wbuf.extend_from_slice(&msg);
    }

    pub fn wants_write(&self) -> bool {
        !self.wbuf.is_empty()
    }

    /// Writes what the socket takes now. True once the queue is empty.
    pub fn flush(&mut self) -> Result<bool> {
        while !self.wbuf.is_empty() {
            match send(self.fd(), &self.wbuf) {
                Ok(0) => return Err(Error::Gone),
                Ok(n) => {
                    self.wbuf.drain(..n);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(false),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => return Err(Error::Gone),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(true)
    }

    /// Reads what is there. Ok(false) when nothing was. A hang-up after
    /// some bytes is reported on the next call, so the last messages (an
    /// error, say) are read first.
    pub fn fill(&mut self) -> Result<bool> {
        if self.eof {
            return Err(Error::Gone);
        }
        let mut got = false;
        loop {
            if self.rbuf.len() > MAX_BUFFERED {
                return Err(Error::Invalid("too much unread"));
            }
            let mut chunk = [0u8; READ_CHUNK];
            match recv(self.fd(), &mut chunk) {
                Ok(0) => {
                    self.eof = true;
                    return if got { Ok(true) } else { Err(Error::Gone) };
                }
                Ok(n) => {
                    self.rbuf.extend_from_slice(&chunk[..n]);
                    got = true;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(got),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// The next whole message read so far.
    pub fn pop(&mut self) -> Result<Option<Message>> {
        match wire::split(&self.rbuf)? {
            Some((m, n)) => {
                self.rbuf.drain(..n);
                Ok(Some(m))
            }
            None => Ok(None),
        }
    }
}

fn set_nonblock_cloexec(fd: RawFd) -> std::io::Result<()> {
    // SAFETY: fcntl on a descriptor we own.
    unsafe {
        let fl = libc::fcntl(fd, libc::F_GETFL);
        if fl < 0 || libc::fcntl(fd, libc::F_SETFL, fl | libc::O_NONBLOCK) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

const CMSG_FDS: usize = 28;

/// Reads bytes; any descriptors that come with them are closed.
fn recv(fd: RawFd, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut iov = libc::iovec {
        iov_base: buf.as_mut_ptr().cast(),
        iov_len: buf.len(),
    };
    // SAFETY: CMSG_SPACE is pure arithmetic.
    let space =
        unsafe { libc::CMSG_SPACE((CMSG_FDS * std::mem::size_of::<RawFd>()) as u32) } as usize;
    // u64 keeps the control buffer aligned for cmsghdr.
    let mut ctl = vec![0u64; space.div_ceil(8)];
    // SAFETY: a zeroed msghdr is valid; we point it at live buffers.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = ctl.as_mut_ptr().cast();
    msg.msg_controllen = (ctl.len() * 8) as _;
    #[cfg(target_os = "linux")]
    let flags = libc::MSG_DONTWAIT | libc::MSG_CMSG_CLOEXEC;
    #[cfg(not(target_os = "linux"))]
    let flags = libc::MSG_DONTWAIT;
    // SAFETY: recvmsg into the buffers set up above.
    let n = unsafe { libc::recvmsg(fd, &mut msg, flags) };
    if n < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: walking the control buffer recvmsg filled, with its macros;
    // each descriptor is ours to close.
    unsafe {
        let mut c = libc::CMSG_FIRSTHDR(&msg);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let data = libc::CMSG_DATA(c);
                let len = (*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize;
                for i in 0..len / std::mem::size_of::<RawFd>() {
                    let raw = std::ptr::read_unaligned(data.cast::<RawFd>().add(i));
                    drop(OwnedFd::from_raw_fd(raw));
                }
            }
            c = libc::CMSG_NXTHDR(&msg, c);
        }
    }
    Ok(n as usize)
}

fn send(fd: RawFd, bytes: &[u8]) -> std::io::Result<usize> {
    #[cfg(target_os = "linux")]
    let flags = libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL;
    #[cfg(not(target_os = "linux"))]
    let flags = libc::MSG_DONTWAIT;
    // SAFETY: send from a live buffer.
    let n = unsafe { libc::send(fd, bytes.as_ptr().cast(), bytes.len(), flags) };
    if n < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(n as usize)
}
