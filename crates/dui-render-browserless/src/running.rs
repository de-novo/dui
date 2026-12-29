//! The worker processes that run now. A worker whose dui is gone has nobody who keeps its limits,
//! so whoever ends dui before its time ends them first.

use std::{
    io,
    process::{Child, Command, Stdio},
    sync::{Mutex, PoisonError},
};

static WORKERS: Mutex<Workers> = Mutex::new(Workers {
    running: Vec::new(),
    are_over: false,
});

struct Workers {
    running: Vec<u32>,
    /// No other one starts.
    are_over: bool,
}

/// Counts a worker as running until its owner has seen its end.
pub(crate) struct Running {
    pid: u32,
    #[cfg(unix)]
    _owner: Option<crate::owner::Owner>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut workers = WORKERS.lock().unwrap_or_else(PoisonError::into_inner);
        workers.running.retain(|worker| *worker != self.pid);
    }
}

/// Starts `command` as a worker.
pub(crate) fn start(command: &mut Command) -> io::Result<(Child, Running)> {
    let mut workers = WORKERS.lock().unwrap_or_else(PoisonError::into_inner);
    if workers.are_over {
        return Err(io::Error::other("dui ends"));
    }
    #[cfg(unix)]
    let owner = crate::owner::Owner::attach(command)?;
    let child = command.spawn()?;
    let running = Running {
        pid: child.id(),
        #[cfg(unix)]
        _owner: owner,
    };
    workers.running.push(running.pid);
    Ok((child, running))
}

/// Ends all workers of this process for good. Their owners see workers that failed.
pub fn end_workers() {
    let mut workers = WORKERS.lock().unwrap_or_else(PoisonError::into_inner);
    workers.are_over = true;
    let running = workers.running.iter().map(u32::to_string);
    let mut kill = Command::new("kill");
    kill.arg("-KILL").args(running);
    if !workers.running.is_empty() {
        let _ = kill.stderr(Stdio::null()).status();
    }
}
