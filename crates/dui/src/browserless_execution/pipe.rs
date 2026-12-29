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
