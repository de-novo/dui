//! Child processes with a deadline and an output limit.
use crate::Result;
use std::{
    io::{self, Read},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

pub enum End {
    Exited(ExitStatus),
    /// Stopped for exceeding its time or output limit.
    Stopped,
}

pub struct Output {
    pub end: End,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Read up to `limit` bytes. One more means the child wrote too much.
fn drain(pipe: Option<impl Read + Send + 'static>, limit: usize) -> Receiver<io::Result<Vec<u8>>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = match pipe {
            Some(pipe) => pipe.take(limit as u64 + 1).read_to_end(&mut bytes),
            None => Ok(0),
        };
        let _ = send.send(result.map(|_| bytes));
    });
    receive
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn run(command: &mut Command, timeout: Duration, limit: usize) -> Result<Output> {
    let end = Instant::now() + timeout;
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut child = Running(child);
    let stdout = drain(child.0.stdout.take(), limit);
    let stderr = drain(child.0.stderr.take(), limit);
    let mut outputs = [Vec::new(), Vec::new()];
    for (pipe, bytes) in [stdout, stderr].iter().zip(&mut outputs) {
        let left = end.saturating_duration_since(Instant::now());
        match pipe.recv_timeout(left) {
            Ok(read) => *bytes = read?,
            Err(_) => return Ok(stopped()),
        }
        if bytes.len() > limit {
            return Ok(stopped());
        }
    }
    let status = loop {
        if let Some(status) = child.0.try_wait()? {
            break status;
        }
        if Instant::now() >= end {
            return Ok(stopped());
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

fn stopped() -> Output {
    Output {
        end: End::Stopped,
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
}
