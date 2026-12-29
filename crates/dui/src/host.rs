use crate::{
    Reply, analysis,
    chromium::Browser,
    failure,
    ports::{CaptureBatchJob, Host, Renderer},
    universal_web::StaticServer,
};
use dui_lang_typescript::instrument::{Fact, Helpers, instrument};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

mod build;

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
/// The process or thread that serves the app until it is dropped.
enum Serving {
    /// A built Nitro server runs in the host process.
    Nitro { _process: Server },
    /// The host process has built a static site and exited.
    Site { _server: StaticServer },
}
pub struct RunningHost {
    _serving: Serving,
    _work: tempfile::TempDir,
    pub(crate) port: u16,
}

const PROBE_HELPERS: Helpers = Helpers {
    typed: include_str!("../../../adapters/vite/probe-helpers.ts"),
    plain: include_str!(concat!(env!("OUT_DIR"), "/vite/probe-helpers.js")),
};

/// The sources of the project with the state probes in them, by file. A source that cannot be
/// instrumented keeps its error, which matters only when the build loads the file.
fn probed_sources(project: &Path, facts: &Value) -> Result<Value, (u8, Value)> {
    let facts: Vec<Fact> =
        Deserialize::deserialize(&facts["facts"]).map_err(|e| failure(3, &e.to_string()))?;
    let mut by_file: BTreeMap<String, Vec<Fact>> = BTreeMap::new();
    for fact in facts {
        by_file.entry(fact.file.clone()).or_default().push(fact);
    }
    let sources = by_file.into_iter().map(|(file, facts)| {
        let source = fs::read(project.join(&file))
            .map_err(|error| format!("{file}: {error}"))
            .and_then(|bytes| instrument(&String::from_utf8_lossy(&bytes), &facts, PROBE_HELPERS));
        let source = match source {
            Ok(code) => json!({ "code": code }),
            Err(error) => json!({ "error": error }),
        };
        (file, source)
    });
    Ok(Value::Object(sources.collect()))
}

/// The host and its module, as one program directory with its request.
fn write_host_program(work: &Path, request: &Value) -> std::io::Result<()> {
    fs::write(work.join("request.json"), request.to_string())?;
    fs::write(
        work.join("module-resolution.mjs"),
        include_str!(concat!(env!("OUT_DIR"), "/vite/module-resolution.mjs")),
    )?;
    fs::write(
        work.join("host.mjs"),
        include_str!(concat!(env!("OUT_DIR"), "/vite/host.mjs")),
    )
}

/// Wait for the host process to finish a static build, or for Nitro to print its port.
fn wait_for_build(server: &mut Server, work: &Path) -> Result<Option<u16>, (u8, Value)> {
    let start = Instant::now();
    loop {
        if let Ok(stdout) = fs::read_to_string(work.join("host.stdout"))
            && let Some(port) = stdout.lines().find_map(|line| {
                line.strip_prefix("➜ Listening on: http://127.0.0.1:")
                    .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
            })
        {
            return Ok(Some(port));
        }
        let status = server.child.try_wait();
        if let Some(status) = status.map_err(|e| failure(3, &e.to_string()))? {
            if status.success() && work.join("result.json").exists() {
                return Ok(None);
            }
            return Err(failure(
                3,
                &fs::read_to_string(work.join("host.log")).unwrap_or_default(),
            ));
        }
        if start.elapsed() > Duration::from_secs(180) {
            return Err(failure(3, "Vite build timed out"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

impl Host for ViteHost {
    type Session = RunningHost;
    fn start(
        &self,
        project: &Path,
        spec: &Path,
        facts: &Value,
    ) -> Result<Self::Session, (u8, Value)> {
        let io = |e: std::io::Error| failure(3, &e.to_string());
        let work = tempfile::tempdir().map_err(io)?;
        let file = |name: &str| work.path().join(name);
        let project = project
            .canonicalize()
            .map_err(|_| failure(2, "invalid project"))?;
        let spec = spec
            .canonicalize()
            .map_err(|_| failure(2, "invalid manifest"))?;
        let sources = probed_sources(&project, facts)?;
        let request = build::request(&project, &spec, work.path(), sources)?;
        write_host_program(work.path(), &request).map_err(io)?;
        let child = Command::new("node")
            .current_dir(work.path())
            .args([file("host.mjs"), file("request.json")])
            .stdin(Stdio::piped())
            .stdout(fs::File::create(file("host.stdout")).map_err(io)?)
            .stderr(fs::File::create(file("host.log")).map_err(io)?)
            .spawn()
            .map_err(io)?;
        let guard = crate::interrupt::kill_on_interrupt(child.id());
        let mut server = Server {
            child,
            _interrupt: guard,
        };
        let (serving, port) = match wait_for_build(&mut server, work.path())? {
            Some(port) => (Serving::Nitro { _process: server }, port),
            None => {
                let server = StaticServer::start(build::site(work.path())?).map_err(io)?;
                let port = server.port;
                (Serving::Site { _server: server }, port)
            }
        };
        HOST_BUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(RunningHost {
            _serving: serving,
            _work: work,
            port,
        })
    }
}

pub(crate) static HOST_BUILDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
