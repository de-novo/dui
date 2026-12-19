use crate::{
    Reply, analysis,
    chromium::Browser,
    failure,
    ports::{CaptureBatchJob, Host, Renderer},
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

/// Upper bound on browsers capturing at once.
const MAX_CONCURRENCY: usize = 4;

pub(crate) fn resolve_capture_concurrency(spec: &Value) -> usize {
    let raw = spec["concurrency"]
        .as_u64()
        .or_else(|| {
            std::env::var("DUI_CONCURRENCY")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
        })
        .map(|n| n as usize)
        // Measured on a 24-page map with dialogs: 1 → 53 s, 2 → 30 s, 3 → 24 s, 4 → 21 s,
        // with identical cells. Half the logical CPUs leaves room for the app's own server.
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get() / 2));
    raw.clamp(1, MAX_CONCURRENCY)
}

/// Browsers kept for parallel capture. Each has its own profile and lives for the whole run,
/// so later batches skip the launch and keep per-browser state such as probed header overlays.
pub(crate) type BrowserPool = Vec<(tempfile::TempDir, Browser)>;

pub(crate) fn parallel_chromium_capture(
    exe: &Path,
    port: u16,
    concurrency: usize,
    pool: &mut BrowserPool,
    jobs: &[CaptureBatchJob<'_>],
) -> Vec<Result<Value, String>> {
    let workers = concurrency.clamp(1, MAX_CONCURRENCY).min(jobs.len());
    while pool.len() < workers {
        let launched = tempfile::tempdir()
            .map_err(|e| e.to_string())
            .and_then(|profile| {
                Browser::local(exe, profile.path(), port)
                    .map(|browser| (profile, browser))
                    .map_err(|e| e.to_string())
            });
        match launched {
            Ok(entry) => pool.push(entry),
            Err(msg) if pool.is_empty() => return jobs.iter().map(|_| Err(msg.clone())).collect(),
            Err(_) => break,
        }
    }
    let next_idx = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Result<Value, String>>>> =
        Mutex::new((0..jobs.len()).map(|_| None).collect());

    std::thread::scope(|scope| {
        for (_, browser) in pool.iter_mut().take(workers) {
            let (next_idx, results) = (&next_idx, &results);
            scope.spawn(move || {
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::SeqCst);
                    if idx >= jobs.len() {
                        break;
                    }
                    let job = &jobs[idx];
                    let outcome = browser
                        .capture(job.spec, job.input, job.width, job.image)
                        .map_err(|e| e.to_string());
                    if let Ok(mut guard) = results.lock() {
                        guard[idx] = Some(outcome);
                    }
                }
            });
        }
    });

    match results.into_inner() {
        Ok(slots) => slots
            .into_iter()
            .map(|entry| {
                entry.unwrap_or_else(|| Err("parallel worker exited without result".into()))
            })
            .collect(),
        Err(_) => (0..jobs.len())
            .map(|_| Err("parallel worker mutex poisoned".into()))
            .collect(),
    }
}
struct Server {
    child: Child,
    _interrupt: crate::interrupt::Guard,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct LazyViteBrowser<'a> {
    project: &'a Path,
    spec: &'a Path,
    facts: &'a Value,
    exe: PathBuf,
    profile: Option<tempfile::TempDir>,
    host: Option<RunningHost>,
    browser: Option<Browser>,
    pool: BrowserPool,
}

impl Renderer for LazyViteBrowser<'_> {
    fn capture(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        if self.browser.is_none() {
            let host = ViteHost
                .start(self.project, self.spec, self.facts)
                .map_err(|(_, v)| v.to_string())?;
            let profile = tempfile::tempdir()?;
            let browser = Browser::local(&self.exe, profile.path(), host.port)?;
            self.host = Some(host);
            self.profile = Some(profile);
            self.browser = Some(browser);
        }
        let browser = self.browser.as_mut().ok_or("browser unavailable")?;
        browser.capture(spec, input, width, image)
    }

    fn capture_batch(&mut self, jobs: &[CaptureBatchJob<'_>]) -> Vec<Result<Value, String>> {
        let concurrency = jobs
            .first()
            .map(|j| resolve_capture_concurrency(j.spec))
            .unwrap_or(1);
        if jobs.len() < 2 || concurrency <= 1 {
            return jobs
                .iter()
                .map(|job| {
                    self.capture(job.spec, job.input, job.width, job.image)
                        .map_err(|e| e.to_string())
                })
                .collect();
        }
        if self.host.is_none() {
            match ViteHost.start(self.project, self.spec, self.facts) {
                Ok(host) => self.host = Some(host),
                Err((_, v)) => {
                    let msg = v.to_string();
                    return (0..jobs.len()).map(|_| Err(msg.clone())).collect();
                }
            }
        }
        let Some(host) = self.host.as_ref() else {
            return (0..jobs.len())
                .map(|_| Err("host unavailable".into()))
                .collect();
        };
        parallel_chromium_capture(&self.exe, host.port, concurrency, &mut self.pool, jobs)
    }

    fn render_back_batch(
        &mut self,
        jobs: &[dui_ports::RenderBackJob<'_>],
    ) -> Vec<Result<f64, String>> {
        let concurrency = crate::host::resolve_capture_concurrency(&serde_json::Value::Null);
        crate::chromium::render_back_in(&mut self.pool, self.browser.as_mut(), concurrency, jobs)
    }
}

pub fn run_with_options(project: &Path, spec: &Path, out: &Path, force: bool) -> Reply {
    crate::surface::dispatch(
        &crate::surface::default_registry(),
        project,
        spec,
        out,
        force,
    )
}

pub(crate) fn run_vite_web_with_facts(
    project: &Path,
    spec: &Path,
    facts: Value,
    out: &Path,
    force: bool,
) -> Reply {
    // Without capture no browser starts (AGENTS.md#never). The dev server serves only the app's
    // shell, so screens come from the router and nothing is fetched.
    if crate::html_map::HtmlLinks::wanted(spec) {
        let mut links = crate::html_map::HtmlLinks::new(Box::new(|| Ok(None)));
        let result = analysis::exercise_with_renderer(
            Some(&mut links),
            facts,
            spec,
            Some(project),
            out,
            None,
            force,
        );
        return match result {
            Ok(mut report) => {
                crate::vue::integrate_source_model(project, out, &mut report)?;
                Ok(report)
            }
            error => error,
        };
    }
    let exe = crate::chromium::executable();
    let browser_version = crate::chromium::version_tag(&exe);
    let mut lazy = LazyViteBrowser {
        project,
        spec,
        facts: &facts,
        exe: exe.clone(),
        profile: None,
        host: None,
        browser: None,
        pool: Vec::new(),
    };
    let renderer = exe.is_file().then_some(&mut lazy as &mut dyn Renderer);
    let result = analysis::exercise_with_renderer(
        renderer,
        facts.clone(),
        spec,
        Some(project),
        out,
        browser_version,
        force,
    );
    match result {
        Ok(mut report) => {
            crate::vue::integrate_source_model(project, out, &mut report)?;
            Ok(report)
        }
        error => error,
    }
}

pub(crate) struct ViteHost;
pub struct RunningHost {
    _server: Server,
    _work: tempfile::TempDir,
    pub(crate) port: u16,
}
impl Host for ViteHost {
    type Session = RunningHost;
    fn start(
        &self,
        project: &Path,
        spec: &Path,
        facts: &Value,
    ) -> Result<Self::Session, (u8, Value)> {
        let work = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
        let file = |name: &str| work.path().join(name);
        fs::create_dir_all(file("vite")).map_err(|e| failure(3, &e.to_string()))?;
        fs::write(
            file("typescript-compiler-discovery.mjs"),
            include_str!(concat!(
                env!("OUT_DIR"),
                "/typescript-compiler-discovery.mjs"
            )),
        )
        .and_then(|_| {
            fs::write(
                file("vite/module-resolution.mjs"),
                include_str!(concat!(env!("OUT_DIR"), "/vite/module-resolution.mjs")),
            )
        })
        .and_then(|_| fs::write(file("facts.json"), facts.to_string()))
        .and_then(|_| {
            fs::write(
                file("vite/host.mjs"),
                include_str!(concat!(env!("OUT_DIR"), "/vite/host.mjs")),
            )
        })
        .and_then(|_| {
            fs::write(
                file("vite/instrument.mjs"),
                include_str!(concat!(env!("OUT_DIR"), "/vite/instrument.mjs")),
            )
        })
        .and_then(|_| {
            fs::write(
                file("vite/parser.mjs"),
                include_str!(concat!(env!("OUT_DIR"), "/vite/parser.mjs")),
            )
        })
        .map_err(|e| failure(3, &e.to_string()))?;
        fs::write(
            file("vite/probe-helpers.ts"),
            include_str!("../../../adapters/vite/probe-helpers.ts"),
        )
        .and_then(|_| {
            fs::write(
                file("vite/probe-helpers.js"),
                include_str!(concat!(env!("OUT_DIR"), "/vite/probe-helpers.js")),
            )
        })
        .map_err(|e| failure(3, &e.to_string()))?;
        fs::write(
            file("vite/nitro.mjs"),
            include_str!(concat!(env!("OUT_DIR"), "/vite/nitro.mjs")),
        )
        .map_err(|e| failure(3, &e.to_string()))?;
        let log = fs::File::create(file("host.log")).map_err(|e| failure(3, &e.to_string()))?;
        let child = Command::new("node")
            .current_dir(work.path())
            .arg(file("vite/host.mjs"))
            .arg(
                project
                    .canonicalize()
                    .map_err(|_| failure(2, "invalid project"))?,
            )
            .arg(
                spec.canonicalize()
                    .map_err(|_| failure(2, "invalid manifest"))?,
            )
            .arg(work.path())
            .stdin(Stdio::piped())
            .stdout(fs::File::create(file("host.stdout")).map_err(|e| failure(3, &e.to_string()))?)
            .stderr(log)
            .spawn()
            .map_err(|e| failure(3, &e.to_string()))?;
        let guard = crate::interrupt::kill_on_interrupt(child.id());
        let mut server = Server {
            child,
            _interrupt: guard,
        };
        let start = Instant::now();
        let port = loop {
            if let Ok(port) = fs::read_to_string(file("port"))
                && let Ok(port) = port.parse::<u16>()
            {
                break port;
            }
            if let Ok(stdout) = fs::read_to_string(file("host.stdout"))
                && let Some(port) = stdout.lines().find_map(|line| {
                    line.strip_prefix("➜ Listening on: http://127.0.0.1:")
                        .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
                })
            {
                break port;
            }
            if server
                .child
                .try_wait()
                .map_err(|e| failure(3, &e.to_string()))?
                .is_some()
            {
                return Err(failure(
                    3,
                    &fs::read_to_string(file("host.log")).unwrap_or_default(),
                ));
            }
            if start.elapsed() > Duration::from_secs(180) {
                return Err(failure(3, "Vite build timed out"));
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        HOST_BUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(RunningHost {
            _server: server,
            _work: work,
            port,
        })
    }
}

pub(crate) static HOST_BUILDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
