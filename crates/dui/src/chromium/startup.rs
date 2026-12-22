//! Owns launching the browser and waiting until it can capture.

use super::{
    Result,
    cdp::{CDP_TIMEOUT, CdpWriter, is_cdp_timeout_for},
    connection::Browser,
    request_policy::ApiMode,
};
use serde_json::{Value, json};
use std::{
    io::BufReader,
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

/// Startup is slower than any steady-state command on a loaded hosted runner: the first
/// headless Chrome after `cargo build` occasionally needs more than one ordinary command
/// timeout. Poll in short intervals, but cap the extra startup wait at 45 s. If the cap
/// expires, capture proceeds so the original DevTools error is returned unchanged.
pub(super) const CDP_STARTUP_TIMEOUT: Duration = Duration::from_secs(5);
const CHROMIUM_STARTUP_BUDGET: Duration = Duration::from_secs(45);
const BROWSER_SPAWN_ATTEMPTS: u32 = 4;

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

impl Browser {
    fn spawn_capture_browser(
        executable: &Path,
        profile: &Path,
    ) -> std::io::Result<(Child, UnixStream, BufReader<UnixStream>)> {
        let (stream, chrome) = UnixStream::pair()?;
        stream.set_read_timeout(Some(CDP_STARTUP_TIMEOUT))?;
        stream.set_write_timeout(Some(CDP_TIMEOUT))?;
        let reader = BufReader::new(stream.try_clone()?);
        let child = Command::new("/bin/sh")
            .args([
                "-c",
                r#"exec "$@" 3<&0 4>&1 </dev/null >/dev/null"#,
                "dui-chromium",
            ])
            .arg(executable)
            .args([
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
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("about:blank")
            .stdin(Stdio::from(OwnedFd::from(chrome.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(chrome)))
            .stderr(Stdio::null())
            .spawn()?;
        Ok((child, stream, reader))
    }

    pub fn local(executable: &Path, profile: &Path, port: u16) -> Result<Self> {
        let mut attempt = 0;
        let (child, stream, reader) = loop {
            attempt += 1;
            match Self::spawn_capture_browser(executable, profile) {
                Ok(parts) => break parts,
                Err(error) => {
                    if attempt < BROWSER_SPAWN_ATTEMPTS && transient_spawn_error(&error) {
                        let delay = startup_retry_backoff(attempt);
                        record_startup_retry("browser-spawn", attempt, &error.to_string(), delay);
                        std::thread::sleep(delay);
                        continue;
                    }
                    return Err(error.into());
                }
            }
        };
        BROWSER_LAUNCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let interrupt = [
            crate::interrupt::kill_on_interrupt(child.id()),
            crate::interrupt::remove_on_interrupt(profile),
        ];
        let mut browser = Self {
            child,
            _interrupt: interrupt,
            cdp: std::sync::Arc::new(CdpWriter {
                stream: std::sync::Mutex::new(stream),
                next_id: Default::default(),
            }),
            reader,
            incoming: Vec::new(),
            visit: 0,
            proxy_done: std::sync::mpsc::channel(),
            proxy_pending: Default::default(),
            in_flight: Default::default(),
            proxy_failures: Default::default(),
            mock_responses: Default::default(),
            generated_get: Default::default(),
            fulfilled: Default::default(),
            responses: Default::default(),
            overlay_probes: Default::default(),
            render_back_session: None,
            api_errors: Default::default(),
            response_ids: Default::default(),
            api_response_ids: Default::default(),
            tracked_api_requests: Default::default(),
            allowed_origin: format!("http://127.0.0.1:{port}"),
            api_mode: ApiMode::Mock,
            api_base_url: None,
            api_proxy_prefixes: Vec::new(),
            api_headers: Vec::new(),
            allow_mutations: false,
            live_api_requests: Default::default(),
            blocked_mutations: Default::default(),
            api_provenance: Default::default(),
            requests: Default::default(),
            auth_flow_cache: None,
            in_html_snapshot: false,
        };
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

pub(crate) static BROWSER_LAUNCHES: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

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
