//! Child processes with a deadline and an output limit.
use crate::Result;
use rustix::process::{Pid, Signal, kill_process};
use std::{
    io::{self, Read},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, Instant},
};

pub enum End {
    Exited(ExitStatus),
    TimedOut,
    /// Stopped for writing more than its limit.
    TooLarge,
}

pub struct Output {
    pub end: End,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

type Drained = (usize, io::Result<Vec<u8>>);

/// Read up to `limit` bytes. One more means the child wrote too much.
fn drain(
    index: usize,
    pipe: Option<impl Read + Send + 'static>,
    limit: usize,
    send: Sender<Drained>,
) {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = match pipe {
            Some(pipe) => pipe.take(limit as u64 + 1).read_to_end(&mut bytes),
            None => Ok(0),
        };
        let _ = send.send((index, result.map(|_| bytes)));
    });
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        stop(&mut self.0);
    }
}

/// Ask a child to end, so that it can remove its own files and children. Kill it only
/// when it does not.
pub fn stop(child: &mut Child) {
    let ended = |child: &mut Child| matches!(child.try_wait(), Ok(Some(_)));
    if ended(child) {
        return;
    }
    if let Some(pid) = i32::try_from(child.id()).ok().and_then(Pid::from_raw) {
        let _ = kill_process(pid, Signal::TERM);
    }
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        if ended(child) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn run(command: &mut Command, timeout: Duration, limit: usize) -> Result<Output> {
    let end = Instant::now() + timeout;
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut child = Running(child);
    let (send, receive) = mpsc::channel();
    drain(0, child.0.stdout.take(), limit, send.clone());
    drain(1, child.0.stderr.take(), limit, send);
    let mut outputs = [Vec::new(), Vec::new()];
    // Whichever ends first: a flood on one pipe must not wait for the other.
    for _ in 0..outputs.len() {
        let left = end.saturating_duration_since(Instant::now());
        let Ok((index, read)) = receive.recv_timeout(left) else {
            return Ok(stopped(End::TimedOut));
        };
        outputs[index] = read?;
        if outputs[index].len() > limit {
            return Ok(stopped(End::TooLarge));
        }
    }
    let status = loop {
        if let Some(status) = child.0.try_wait()? {
            break status;
        }
        if Instant::now() >= end {
            return Ok(stopped(End::TimedOut));
        }
        thread::sleep(Duration::from_millis(1));
    };
    let [stdout, stderr] = outputs;
    Ok(Output {
        end: End::Exited(status),
        stdout,
        stderr,
    })
}

fn stopped(end: End) -> Output {
    Output {
        end,
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
}
