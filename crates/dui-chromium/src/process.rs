//! Owns starting the browser process with its DevTools pipe.

use crate::cdp::CDP_TIMEOUT;
use std::{
    io::BufReader,
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

/// A started browser process and the caller's end of its DevTools pipe.
pub struct BrowserProcess {
    pub child: Child,
    pub stream: UnixStream,
    pub reader: BufReader<UnixStream>,
}

impl BrowserProcess {
    /// `name` is what the process list shows for the shell that connects the pipe.
    pub fn spawn(
        executable: &Path,
        name: &str,
        args: &[&str],
        profile: &Path,
        read_timeout: Option<Duration>,
    ) -> std::io::Result<Self> {
        let (stream, chrome) = UnixStream::pair()?;
        stream.set_read_timeout(read_timeout)?;
        stream.set_write_timeout(Some(CDP_TIMEOUT))?;
        let reader = BufReader::new(stream.try_clone()?);
        let child = Command::new("/bin/sh")
            .args(["-c", r#"exec "$@" 3<&0 4>&1 </dev/null >/dev/null"#, name])
            .arg(executable)
            .args(args)
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("about:blank")
            .stdin(Stdio::from(OwnedFd::from(chrome.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(chrome)))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            child,
            stream,
            reader,
        })
    }
}
