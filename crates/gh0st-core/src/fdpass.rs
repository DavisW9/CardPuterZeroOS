//! One message with one file descriptor over a Unix socket (`SCM_RIGHTS`):
//! root's helper hands the shell a keyboard of an app's own, and Keyboard
//! its USB nodes, so no node needs to be open to the user.

use std::io;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};

/// Sends `msg` with `fd` attached.
pub fn send(sock: RawFd, msg: &[u8], fd: RawFd) -> io::Result<()> {
    let mut iov = libc::iovec {
        iov_base: msg.as_ptr() as *mut libc::c_void,
        iov_len: msg.len(),
    };
    let space = unsafe { libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) } as usize;
    let mut control = vec![0u8; space];
    // SAFETY: an all-zero msghdr is valid; it points at one iovec and a
    // control buffer of CMSG_SPACE for one fd, filled through the CMSG
    // macros before the send.
    unsafe {
        let mut hdr: libc::msghdr = std::mem::zeroed();
        hdr.msg_iov = &mut iov;
        hdr.msg_iovlen = 1;
        hdr.msg_control = control.as_mut_ptr().cast();
        hdr.msg_controllen = space as _;
        let c = libc::CMSG_FIRSTHDR(&hdr);
        (*c).cmsg_level = libc::SOL_SOCKET;
        (*c).cmsg_type = libc::SCM_RIGHTS;
        (*c).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<RawFd>() as u32) as _;
        std::ptr::write_unaligned(libc::CMSG_DATA(c) as *mut RawFd, fd);
        if libc::sendmsg(sock, &hdr, 0) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Waits up to `ms` for one message, and the descriptor that came with it.
/// An end of stream is `UnexpectedEof`; a wait that runs out, `TimedOut`.
pub fn recv(sock: RawFd, ms: u64) -> io::Result<(Vec<u8>, Option<OwnedFd>)> {
    let mut pfd = libc::pollfd {
        fd: sock,
        events: libc::POLLIN,
        revents: 0,
    };
    let end = crate::rt::now_ms() + ms;
    loop {
        let left = end.saturating_sub(crate::rt::now_ms());
        // SAFETY: one pollfd on the stack.
        let r = unsafe { libc::poll(&mut pfd, 1, left.min(i32::MAX as u64) as i32) };
        if r > 0 {
            break;
        }
        if r == 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
    let mut buf = vec![0u8; 512];
    let mut iov = libc::iovec {
        iov_base: buf.as_mut_ptr().cast(),
        iov_len: buf.len(),
    };
    let space = unsafe { libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) } as usize;
    let mut control = vec![0u8; space];
    // SAFETY: an all-zero msghdr is valid; it points at a buffer and a
    // control buffer of their own lengths, read back through the CMSG
    // macros, which stop at what the kernel filled.
    unsafe {
        let mut hdr: libc::msghdr = std::mem::zeroed();
        hdr.msg_iov = &mut iov;
        hdr.msg_iovlen = 1;
        hdr.msg_control = control.as_mut_ptr().cast();
        hdr.msg_controllen = space as _;
        #[cfg(target_os = "linux")]
        let flags = libc::MSG_CMSG_CLOEXEC;
        #[cfg(not(target_os = "linux"))]
        let flags = 0;
        let n = libc::recvmsg(sock, &mut hdr, flags);
        if n < 0 {
            return Err(io::Error::last_os_error());
        }
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf.truncate(n as usize);
        let mut fd = None;
        let mut c = libc::CMSG_FIRSTHDR(&hdr);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let got = std::ptr::read_unaligned(libc::CMSG_DATA(c) as *const RawFd);
                // A second one, never sent, would leak: keep the first.
                if fd.is_none() {
                    fd = Some(OwnedFd::from_raw_fd(got));
                } else {
                    libc::close(got);
                }
            }
            c = libc::CMSG_NXTHDR(&hdr, c);
        }
        Ok((buf, fd))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;

    #[test]
    fn a_descriptor_crosses_with_its_message() {
        let (a, b) = UnixStream::pair().unwrap();
        let (mut r, w) = UnixStream::pair().unwrap();
        send(a.as_raw_fd(), b"node event9", w.as_raw_fd()).unwrap();
        let (msg, fd) = recv(b.as_raw_fd(), 1000).unwrap();
        assert_eq!(msg, b"node event9");
        // What is written through the copy arrives at the other end.
        let mut got = std::fs::File::from(fd.expect("the fd came"));
        got.write_all(b"hi").unwrap();
        let mut buf = [0u8; 2];
        r.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"hi");
    }

    #[test]
    fn a_closed_end_and_silence_say_which() {
        let (a, b) = UnixStream::pair().unwrap();
        assert_eq!(
            recv(b.as_raw_fd(), 20).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        drop(a);
        assert_eq!(
            recv(b.as_raw_fd(), 20).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
