//! A plugin can leave an inherited pipe open even after its parent exits.
//! Draining either stream must respect the build's backstop.
use std::{
    io::{self, Read},
    os::fd::AsRawFd,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub(super) struct Deadline {
    start: Instant,
    limit: Duration,
}

impl Deadline {
    pub(super) fn new(limit: Duration) -> Self {
        Self {
            start: Instant::now(),
            limit,
        }
    }

    pub(super) fn elapsed(self) -> bool {
        self.start.elapsed() >= self.limit
    }

    pub(super) fn pipe<T: AsRawFd>(self, handle: T) -> io::Result<Pipe<T>> {
        let fd = handle.as_raw_fd();
        // SAFETY: handle owns the parent's end of a freshly created pipe.
        // No flags on the child's opposite end are changed.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags == -1 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } == -1
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Pipe {
            handle,
            deadline: self,
        })
    }
}

pub(super) struct Pipe<T> {
    handle: T,
    deadline: Deadline,
}

impl<T> Pipe<T> {
    fn attempt<R>(&mut self, mut op: impl FnMut(&mut T) -> io::Result<R>) -> io::Result<R> {
        while !self.deadline.elapsed() {
            match op(&mut self.handle) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                result => return result,
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

impl<T: Read> Read for Pipe<T> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.attempt(|pipe| pipe.read(bytes))
    }
}

/// Consume discarded bytes too. A full diagnostic pipe would stall the child.
pub(super) fn drain(
    deadline: Deadline,
    source: impl Read + AsRawFd,
    limit: u64,
) -> io::Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    let mut pipe = deadline.pipe(source)?;
    (&mut pipe).take(limit).read_to_end(&mut bytes)?;
    let discarded = io::copy(&mut pipe, &mut io::sink())?;
    Ok((bytes, discarded != 0))
}

/// Preserve the beginning and the final failure of a verbose toolchain.
/// The second half of the retained bytes acts as a ring until EOF.
pub(super) fn diagnostics(deadline: Deadline, source: impl Read + AsRawFd) -> io::Result<Vec<u8>> {
    const HALF: usize = 512 << 10;
    let mut input = deadline.pipe(source)?;
    let mut bytes = Vec::new();
    (&mut input)
        .take((2 * HALF) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() < 2 * HALF {
        return Ok(bytes);
    }
    let tail = &mut bytes[HALF..];
    let mut next = 0;
    let mut truncated = false;
    loop {
        match input.read(&mut tail[next..]) {
            Ok(0) => break,
            Ok(count) => {
                truncated = true;
                next = (next + count) % HALF;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    if truncated {
        tail.rotate_left(next);
        bytes.splice(
            HALF..HALF,
            b"\n[diagnostics truncated at 1 MiB]\n".iter().copied(),
        );
    }
    Ok(bytes)
}
