//! Owns launching the browser and waiting until it can capture.

use super::{
    Result,
    api_rules::ApiRules,
    cdp::{CDP_TIMEOUT, CdpWriter, is_cdp_timeout_for},
    connection::Browser,
    network::PageNetwork,
    request_policy::ApiMode,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::BufReader,
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

/// Startup is slower than any steady-state command on a loaded hosted runner: the first
/// headless Chrome after `cargo build` occasionally needs more than one ordinary command
/// timeout. Poll in short intervals, but cap the extra startup wait at 45 s. If the cap
/// expires, capture proceeds so the original DevTools error is returned unchanged.
pub(super) const CDP_STARTUP_TIMEOUT: Duration = Duration::from_secs(5);
const CHROMIUM_STARTUP_BUDGET: Duration = Duration::from_secs(45);
const BROWSER_SPAWN_ATTEMPTS: u32 = 4;

pub(crate) static BROWSER_LAUNCHES: AtomicU64 = AtomicU64::new(0);

fn startup_retry_backoff(retry: u32) -> Duration {
    if retry <= 1 {
        Duration::from_millis(500)
    } else if retry == 2 {
        Duration::from_secs(1)
    } else {
        Duration::from_secs(2)
    }
}

fn transient_spawn_error(error: &std::io::Error) -> bool {
    error.raw_os_error() == Some(11) || error.kind() == std::io::ErrorKind::WouldBlock
}

/// Errors observed while Chrome is still initializing its target pipeline. They are retryable
/// only inside the explicit startup handshake; after the budget expires the real capture error
/// still surfaces unchanged.
fn transient_startup_probe_error(message: &str) -> bool {
    [
        "Browser.getVersion",
        "Target.createBrowserContext",
        "Target.createTarget",
        "Target.attachToTarget",
    ]
    .iter()
    .any(|method| is_cdp_timeout_for(method, message))
        || matches!(
            message,
            "missing context" | "missing target" | "missing session"
        )
}

fn startup_events_store() -> &'static std::sync::Mutex<Vec<Value>> {
    static EVENTS: std::sync::OnceLock<std::sync::Mutex<Vec<Value>>> = std::sync::OnceLock::new();
    EVENTS.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

fn record_startup_retry(kind: &str, retry: u32, error: &str, delay: Duration) {
    if let Ok(mut events) = startup_events_store().lock() {
        events.push(json!({
            "kind": kind,
            "retry": retry,
            "error": error,
            "delayMs": delay.as_millis() as u64,
        }));
    }
}

pub(crate) fn browser_startup_report() -> Option<Value> {
    let events = startup_events_store()
        .lock()
        .map(|mut events| std::mem::take(&mut *events))
        .unwrap_or_default();
    (!events.is_empty()).then(|| {
        json!({
            "startupBudgetMs": CHROMIUM_STARTUP_BUDGET.as_millis() as u64,
            "probeTimeoutMs": CDP_STARTUP_TIMEOUT.as_millis() as u64,
            "maxSpawnAttempts": BROWSER_SPAWN_ATTEMPTS,
            "retries": events,
        })
    })
}

/// A started browser process and dui's end of its DevTools pipe.
pub(super) struct BrowserProcess {
    child: Child,
    stream: UnixStream,
    reader: BufReader<UnixStream>,
}

impl BrowserProcess {
    /// `name` is what the process list shows for the shell that connects the pipe.
    pub(super) fn spawn(
        executable: &Path,
        name: &str,
        args: &[&str],
        profile: &Path,
        read_timeout: Duration,
    ) -> std::io::Result<Self> {
        let (stream, chrome) = UnixStream::pair()?;
        stream.set_read_timeout(Some(read_timeout))?;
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

    pub(super) fn into_browser(self, profile: &Path, rules: ApiRules) -> Browser {
        BROWSER_LAUNCHES.fetch_add(1, Ordering::Relaxed);
        let interrupt = [
            crate::interrupt::kill_on_interrupt(self.child.id()),
            crate::interrupt::remove_on_interrupt(profile),
        ];
        let cdp = Arc::new(CdpWriter {
            stream: Mutex::new(self.stream),
            next_id: AtomicU64::default(),
        });
        Browser {
            child: self.child,
            _interrupt: interrupt,
            network: PageNetwork::new(cdp.clone(), rules),
            cdp,
            reader: self.reader,
            incoming: Vec::new(),
            render_back_session: None,
            overlay_probes: BTreeMap::new(),
            auth_flow_cache: None,
            #[cfg(test)]
            open_trace: None,
        }
    }
}

const CAPTURE_ARGS: [&str; 12] = [
    "--remote-debugging-pipe",
    "--headless",
    "--disable-background-networking",
    "--no-first-run",
    "--no-default-browser-check",
    "--use-mock-keychain",
    "--password-store=basic",
    "--disable-component-update",
    "--disable-sync",
    "--disable-extensions",
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
    "--disable-dev-shm-usage",
];

fn spawn_capture_browser(
    executable: &Path,
    profile: &Path,
    args: &[&str],
) -> std::io::Result<BrowserProcess> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let spawned = BrowserProcess::spawn(
            executable,
            "dui-chromium",
            args,
            profile,
            CDP_STARTUP_TIMEOUT,
        );
        match spawned {
            Err(error) if attempt < BROWSER_SPAWN_ATTEMPTS && transient_spawn_error(&error) => {
                let delay = startup_retry_backoff(attempt);
                record_startup_retry("browser-spawn", attempt, &error.to_string(), delay);
                std::thread::sleep(delay);
            }
            finished => return finished,
        }
    }
}

impl Browser {
    pub fn local(executable: &Path, profile: &Path, port: u16) -> Result<Self> {
        Self::start_local(executable, profile, port, &CAPTURE_ARGS)
    }

    /// Software graphics for the opt-in, locally built GPUI viewer only.
    #[cfg(test)]
    pub(super) fn viewer(executable: &Path, profile: &Path, port: u16) -> Result<Self> {
        let mut args = CAPTURE_ARGS.to_vec();
        if cfg!(target_os = "linux") {
            args.extend(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]);
        }
        Self::start_local(executable, profile, port, &args)
    }

    fn start_local(executable: &Path, profile: &Path, port: u16, args: &[&str]) -> Result<Self> {
        let origin = format!("http://127.0.0.1:{port}");
        let mut browser = spawn_capture_browser(executable, profile, args)?
            .into_browser(profile, ApiRules::new(origin, ApiMode::Mock, false));
        browser.wait_until_ready();
        browser
            .reader
            .get_ref()
            .set_read_timeout(Some(CDP_TIMEOUT))?;
        Ok(browser)
    }

    /// Exercise the same browser/context/target/attach path the first capture needs before
    /// capture work starts. `Browser.getVersion` alone can answer while Chrome's target service
    /// is still unavailable on a loaded runner. Ordinary commands keep their own timeout; if
    /// this handshake cannot prove readiness, the caller proceeds anyway so the original
    /// command error surfaces unchanged. Every additional probe is recorded in the report.
    fn wait_until_ready(&mut self) {
        let started = std::time::Instant::now();
        let mut retry = 0;
        loop {
            match self.probe_capture_startup() {
                Ok(()) => return,
                Err(error) => {
                    let message = error.to_string();
                    if !transient_startup_probe_error(&message)
                        || started.elapsed() >= CHROMIUM_STARTUP_BUDGET
                    {
                        return;
                    }
                    retry += 1;
                    let delay = startup_retry_backoff(retry);
                    record_startup_retry("browser-startup", retry, &message, delay);
                    std::thread::sleep(delay);
                }
            }
        }
    }

    fn probe_capture_startup(&mut self) -> Result<()> {
        self.call(None, "Browser.getVersion", json!({}))?;
        let ctx = self.call(None, "Target.createBrowserContext", json!({}))?["browserContextId"]
            .as_str()
            .ok_or("missing context")?
            .to_owned();
        let probe = (|| -> Result<()> {
            let target = self.call(
                None,
                "Target.createTarget",
                json!({"url":"about:blank","browserContextId":ctx.clone()}),
            )?["targetId"]
                .as_str()
                .ok_or("missing target")?
                .to_owned();
            let attached = self.call(
                None,
                "Target.attachToTarget",
                json!({"targetId":target.clone(),"flatten":true}),
            )?;
            attached["sessionId"].as_str().ok_or("missing session")?;
            let _ = self.call(None, "Target.closeTarget", json!({"targetId":target}));
            Ok(())
        })();
        let _ = self.call(
            None,
            "Target.disposeBrowserContext",
            json!({"browserContextId":ctx}),
        );
        probe
    }
}

#[cfg(test)]
mod tests {
    use crate::chromium::startup::{
        startup_retry_backoff, transient_spawn_error, transient_startup_probe_error,
    };

    #[test]
    fn transient_spawn_error_only_covers_eagain_style_resource_pressure() {
        assert!(transient_spawn_error(&std::io::Error::from_raw_os_error(
            11
        )));
        assert!(transient_spawn_error(&std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            "would block"
        )));
        assert!(!transient_spawn_error(&std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "missing executable"
        )));
        assert!(!transient_spawn_error(&std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "not executable"
        )));
    }

    #[test]
    fn startup_probe_classification_covers_only_startup_transients() {
        for message in [
            "Chromium did not answer Browser.getVersion within 5 s",
            "Chromium did not answer Target.createBrowserContext within 5 s",
            "Chromium did not answer Target.createTarget within 5 s",
            "Chromium did not answer Target.attachToTarget within 5 s",
            "missing context",
            "missing target",
            "missing session",
        ] {
            assert!(transient_startup_probe_error(message), "{message}");
        }
        for message in [
            "Chromium did not answer Page.navigate within 5 s",
            "Chromium disconnected during Target.attachToTarget",
            "Target.attachToTarget: invalid target",
            "missing path",
        ] {
            assert!(!transient_startup_probe_error(message), "{message}");
        }
    }

    #[test]
    fn startup_retry_backoff_is_exponential_and_bounded() {
        assert_eq!(
            startup_retry_backoff(1),
            std::time::Duration::from_millis(500)
        );
        assert_eq!(startup_retry_backoff(2), std::time::Duration::from_secs(1));
        assert_eq!(startup_retry_backoff(3), std::time::Duration::from_secs(2));
        assert_eq!(startup_retry_backoff(8), std::time::Duration::from_secs(2));
    }
}
