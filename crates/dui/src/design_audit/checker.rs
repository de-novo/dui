//! One invocation per verified cell. Drain both output pipes while writing
//! the input so a plugin cannot block the caller on a full pipe.
use super::manifest::Plugin;
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    path::Path,
    process::{Child, Command, ExitStatus, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_OUTPUT: usize = 8 * 1024 * 1024;

pub(super) fn run(
    root: &Path,
    plugin: &Plugin,
    input: Arc<[u8]>,
    index: usize,
) -> Result<Value, String> {
    let mut command = if plugin
        .path
        .as_os_str()
        .as_encoded_bytes()
        .ends_with(b".mjs")
    {
        let mut node = Command::new("node");
        node.arg(&plugin.path);
        node
    } else {
        Command::new(&plugin.path)
    };
    let result = invoke(command.current_dir(root), input, TIMEOUT, MAX_OUTPUT)
        .map_err(|error| format!("{}: {error}", plugin.name))?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        let message = match stderr.trim() {
            "" => "plugin failed",
            message => message,
        };
        return Err(format!("{}: {message}", plugin.name));
    }
    serde_json::from_slice(&result.stdout)
        .map_err(|_| format!("{}: expected a JSON response for cell {index}", plugin.name))
}

enum Pipe {
    Input,
    Output(Vec<u8>),
    Error(Vec<u8>),
}

fn drain(mut pipe: impl Read, remaining: &AtomicUsize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = [0; 8192];
    loop {
        let count = match pipe.read(&mut chunk) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            return Ok(bytes);
        }
        if remaining
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |bytes| {
                bytes.checked_sub(count)
            })
            .is_err()
        {
            return Err(io::Error::other("plugin output limit exceeded"));
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
}

fn finish(child: &mut Child, deadline: Instant) -> io::Result<ExitStatus> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(timeout)?;
        thread::sleep(remaining.min(Duration::from_millis(5)));
    }
}

fn timeout() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "plugin timed out")
}

fn exchange(
    child: &mut Child,
    input: Arc<[u8]>,
    deadline: Instant,
    limit: usize,
) -> io::Result<Output> {
    let mut stdin = child.stdin.take().expect("piped plugin stdin");
    let stdout = child.stdout.take().expect("piped plugin stdout");
    let stderr = child.stderr.take().expect("piped plugin stderr");
    let remaining = Arc::new(AtomicUsize::new(limit));
    let (sender, receiver) = mpsc::channel();
    let written = sender.clone();
    thread::Builder::new().spawn(move || {
        let result = stdin.write_all(&input);
        drop(stdin);
        let _ = written.send(result.map(|()| Pipe::Input));
    })?;
    let read = sender.clone();
    let budget = remaining.clone();
    thread::Builder::new().spawn(move || {
        let _ = read.send(drain(stdout, &budget).map(Pipe::Output));
    })?;
    thread::Builder::new().spawn(move || {
        let _ = sender.send(drain(stderr, &remaining).map(Pipe::Error));
    })?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    for _ in 0..3 {
        let wait = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(wait).map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => timeout(),
            mpsc::RecvTimeoutError::Disconnected => {
                io::Error::other("plugin pipe closed unexpectedly")
            }
        })? {
            Ok(Pipe::Input) => {}
            Ok(Pipe::Output(bytes)) => stdout = bytes,
            Ok(Pipe::Error(bytes)) => stderr = bytes,
            // A successful exit cannot vouch for a partially delivered cell.
            Err(error) => return Err(error),
        }
    }
    Ok(Output {
        status: finish(child, deadline)?,
        stdout,
        stderr,
    })
}

pub(super) fn invoke(
    command: &mut Command,
    input: Arc<[u8]>,
    timeout: Duration,
    limit: usize,
) -> io::Result<Output> {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let _guard = crate::interrupt::kill_on_interrupt(child.id());
    let result = exchange(&mut child, input, Instant::now() + timeout, limit);
    if result.is_err() {
        #[cfg(unix)]
        {
            // SAFETY: the unreaped child leads its own process group. Kill
            // helpers holding inherited pipes too, never the caller's group.
            unsafe {
                libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
