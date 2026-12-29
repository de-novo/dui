//! Cleanup when a run is interrupted.
//!
//! Staging directories, browser profiles and child processes are released by `Drop`, which
//! does not run when the process is killed. Each one registers here while it lives. The first
//! registration starts a thread that waits for SIGINT, SIGTERM or SIGHUP, kills the registered
//! processes, removes the registered directories and exits with 128 + the signal number, as
//! the default action would.

use std::{
    fs, io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, Once},
};

#[derive(Clone, PartialEq)]
enum Resource {
    Dir(PathBuf),
    Process(u32),
    PrivateGroup(u32),
}

static REGISTERED: Mutex<Vec<Resource>> = Mutex::new(Vec::new());
static WATCH: Once = Once::new();
/// How often a directory is tried to be removed.
const REMOVALS: u32 = 10;
/// The signal being handled, or 0.
static SIGNAL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// After an interrupt, the main thread must not finish first: work fails once the browsers are
/// killed, and returning would exit with that error before cleanup is done. It waits here for
/// the cleanup thread to exit the process with 128 + the signal number.
pub(crate) fn wait_if_interrupted() {
    while SIGNAL.load(std::sync::atomic::Ordering::SeqCst) != 0 {
        std::thread::park_timeout(std::time::Duration::from_millis(100));
    }
}

/// Unregisters its resource when dropped, after the owner released it the normal way.
pub(crate) struct Guard(Resource);

impl Drop for Guard {
    fn drop(&mut self) {
        if let Resource::PrivateGroup(leader) = self.0 {
            end_group(leader);
        }
        if let Ok(mut registered) = REGISTERED.lock()
            && let Some(at) = registered.iter().position(|r| *r == self.0)
        {
            registered.remove(at);
        }
    }
}

fn register(resource: Resource) -> Guard {
    watch();
    if let Ok(mut registered) = REGISTERED.lock() {
        registered.push(resource.clone());
    }
    Guard(resource)
}

/// Remove `path` if dui is interrupted before the guard is dropped.
pub(crate) fn remove_on_interrupt(path: &Path) -> Guard {
    register(Resource::Dir(path.to_path_buf()))
}

/// Kill process `pid` if dui is interrupted before the guard is dropped.
pub(crate) fn kill_on_interrupt(pid: u32) -> Guard {
    register(Resource::Process(pid))
}

/// Register the new group before interrupt cleanup can snapshot the registry.
/// Helpers go with the leader on both interrupt and normal completion.
pub(crate) fn spawn_private(command: &mut Command) -> io::Result<(Child, Guard)> {
    watch();
    let mut registered = REGISTERED
        .lock()
        .map_err(|_| io::Error::other("interrupted registry"))?;
    if SIGNAL.load(std::sync::atomic::Ordering::SeqCst) != 0 {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let child = command.process_group(0).spawn()?;
    let resource = Resource::PrivateGroup(child.id());
    registered.push(resource.clone());
    Ok((child, Guard(resource)))
}

fn end_group(leader: u32) {
    if let Ok(group) = libc::pid_t::try_from(leader)
        && group > 1
    {
        // SAFETY: this task created the group. Never signal an inherited group.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
}

/// Whether whoever started dui wants it to go on after `signal`, as `nohup` does.
fn is_ignored(signal: i32) -> bool {
    let mut current = std::mem::MaybeUninit::<libc::sigaction>::uninit();
    // SAFETY: without a new action the call only writes the current one into valid memory.
    let status = unsafe { libc::sigaction(signal, std::ptr::null(), current.as_mut_ptr()) };
    // SAFETY: a successful call initializes the whole structure.
    status == 0 && unsafe { current.assume_init() }.sa_sigaction == libc::SIG_IGN
}

fn watch() {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    WATCH.call_once(|| {
        let answered = [SIGINT, SIGTERM, SIGHUP].into_iter();
        let answered = answered.filter(|signal| !is_ignored(*signal));
        let Ok(mut signals) = signal_hook::iterator::Signals::new(answered) else {
            return;
        };
        std::thread::spawn(move || {
            if let Some(signal) = signals.forever().next() {
                SIGNAL.store(signal, std::sync::atomic::Ordering::SeqCst);
                release();
                std::process::exit(128 + signal);
            }
        });
    });
}

fn release() {
    // Processes first, so nothing is still writing into a directory being removed.
    dui_render_browserless::end_workers();
    let registered = REGISTERED.lock().map(|r| r.clone()).unwrap_or_default();
    for resource in &registered {
        if let Resource::PrivateGroup(leader) = resource {
            end_group(*leader);
        } else if let Resource::Process(pid) = resource {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
        }
    }
    for resource in &registered {
        if let Resource::Dir(dir) = resource {
            remove(dir);
        }
    }
}

/// Removes `dir`, also while a thread that does not know of the end yet writes a last file.
fn remove(dir: &Path) {
    for _ in 0..REMOVALS {
        if fs::remove_dir_all(dir).is_ok() || !dir.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
