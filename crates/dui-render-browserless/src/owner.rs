//! A private process group per CLI worker. The group leader holds the read end of a
//! pipe from dui. It can end even a busy server entry without granting Node threads,
//! running code in the document or depending on a temporary directory.
use std::{
    env,
    io::{self, Read, Write},
    os::{
        fd::OwnedFd,
        unix::{net::UnixStream, process::CommandExt},
    },
    process::{Child, Command, Stdio},
    sync::OnceLock,
    time::Duration,
};

const WATCH: &str = "--dui-worker-owner";
static CLI: OnceLock<()> = OnceLock::new();

/// Called by the CLI before it creates temporary files or starts any threads.
/// Other embedders cannot assume their executable understands this private mode.
pub fn init_worker_owner() {
    if env::args_os().nth(1).is_some_and(|arg| arg == WATCH) {
        std::process::exit(if watch().is_ok() { 0 } else { 1 });
    }
    let _ = CLI.set(());
}

fn watch() -> io::Result<()> {
    // SAFETY: these calls only query the current process. Never signal an inherited group.
    if unsafe { libc::getpgrp() != libc::getpid() } {
        return Err(io::Error::other("expected a private worker group"));
    }
    let mut input = io::stdin().lock();
    let mut caller = [0; 4];
    input.read_exact(&mut caller)?;
    // SAFETY: getppid takes no arguments. The caller waits for readiness before spawning Node.
    if unsafe { libc::getppid() } != i32::from_ne_bytes(caller) {
        return Err(io::Error::other("worker caller changed"));
    }
    io::stdout().write_all(b"ready\n")?;
    if input.read(&mut [0])? == 0 {
        // SAFETY: zero selects only our own group. No process ID supplied by the
        // application is ever used as a signal target.
        unsafe { libc::kill(0, libc::SIGKILL) };
    }
    Ok(())
}

pub(crate) struct Owner(Child);

impl Owner {
    pub(crate) fn attach(command: &mut Command) -> io::Result<Option<Self>> {
        if CLI.get().is_none() {
            return Ok(None);
        }
        // A stalled helper must not block other spawns or interrupt cleanup forever.
        let (mut reply, output) = UnixStream::pair()?;
        reply.set_read_timeout(Some(Duration::from_secs(2)))?;
        // A build may replace the binary while the viewer is still running.
        // Linux reports the removed path with a " (deleted)" suffix.
        #[cfg(target_os = "linux")]
        let executable = "/proc/self/exe";
        #[cfg(not(target_os = "linux"))]
        let executable = env::current_exe()?;
        let mut owner = Self(
            Command::new(executable)
                .arg(WATCH)
                .process_group(0)
                .stdin(Stdio::piped())
                .stdout(OwnedFd::from(output))
                .stderr(Stdio::null())
                .spawn()?,
        );
        let child = &mut owner.0;
        child
            .stdin
            .as_mut()
            .expect("owner pipe")
            .write_all(&std::process::id().to_ne_bytes())?;
        let mut ready = [0; 6];
        reply.read_exact(&mut ready)?;
        if &ready != b"ready\n" {
            return Err(io::Error::other("worker owner did not start"));
        }
        command
            .process_group(child.id() as i32)
            .arg("--owned-by-dui");
        Ok(Some(owner))
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // The caller has already reaped the worker, or spawn failed. Stop the
        // owner before closing its pipe, including when startup timed out.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
