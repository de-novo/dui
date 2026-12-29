//! Local, opt-in server and CLI measurements. Never infer browser frame rates, pixel
//! accuracy or a safety audit from successful model reads.
use crate::{
    Result,
    files::{hash_file, join, read},
    fixture::{list, snapshot, stamp, verify, write_page},
    json::{self, Json, obj},
    process::{self, End},
    proof::require,
    watch,
};
use std::{
    env, fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default)]
pub struct Options {
    /// Measure peak memory of separate maps through the system's `time` command.
    pub map_rss: bool,
    /// Watch the inputs for changes that are undone before a measurement ends.
    pub observe_inputs: bool,
}

/// How much to map. A release decision needs [`Scale::RELEASE`].
#[derive(Clone, Copy)]
pub struct Scale {
    pub repeats: usize,
    /// Pages in the large project, each with 60 items.
    pub pages: usize,
    /// Items on the dense page.
    pub items: usize,
}

impl Scale {
    pub const RELEASE: Self = Self {
        repeats: 1000,
        pages: 1000,
        items: 10_000,
    };
}

/// Parse only the private statistics file, never the process's stderr.
pub fn map_peak(system: &str, output: &str) -> Result<u64> {
    const SUFFIX: &str = "maximum resident set size";
    let mac = match system {
        "macos" => true,
        "linux" => false,
        _ => return Err("Unsupported RSS platform".into()),
    };
    let records: Vec<&str> = output
        .lines()
        .filter(|line| {
            if mac {
                line.contains(SUFFIX)
            } else {
                !line.trim().is_empty()
            }
        })
        .collect();
    let [record] = records[..] else {
        return Err("Expected one map peak".into());
    };
    let digits = if mac {
        record
            .trim()
            .strip_suffix(SUFFIX)
            .filter(|value| value.ends_with(char::is_whitespace))
            .map(str::trim_end)
    } else {
        Some(record)
    };
    digits
        .filter(|digits| digits.bytes().all(|c| c.is_ascii_digit()))
        .and_then(|digits| digits.parse::<u64>().ok())
        .and_then(|value| value.checked_mul(if mac { 1 } else { 1024 }))
        .filter(|bytes| (1..=9_007_199_254_740_991).contains(bytes))
        .ok_or_else(|| "Invalid map peak".into())
}

fn milliseconds(elapsed: Duration) -> f64 {
    elapsed.as_secs_f64() * 1000.0
}

/// The local viewer. It stops with its caller, on success or failure.
struct Viewer {
    child: Child,
    url: String,
}

impl Viewer {
    fn open(command: &mut Command) -> Result<Self> {
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut viewer = Self {
            child,
            url: String::new(),
        };
        let stdout = viewer.child.stdout.take().ok_or("No viewer output")?;
        let (send, receive) = mpsc::channel();
        // Keep reading after the address, so the viewer never blocks on a full pipe.
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(|line| line.ok()) {
                if let Some(url) = address(&line) {
                    let _ = send.send(url);
                }
            }
        });
        viewer.url =
            receive
                .recv_timeout(Duration::from_secs(15))
                .map_err(|error| match error {
                    mpsc::RecvTimeoutError::Timeout => "Viewer did not start",
                    mpsc::RecvTimeoutError::Disconnected => "Viewer exited",
                })?;
        Ok(viewer)
    }

    fn get(&self, agent: &ureq::Agent, path: &str) -> Result<Json> {
        let mut response = agent.get(format!("{}{path}", self.url)).call()?;
        require(response.status().is_success(), "Unexpected viewer response")?;
        let body = response.body_mut().with_config().limit(256 * 1024 * 1024);
        json::parse(&body.read_to_vec()?)
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        process::stop(&mut self.child);
    }
}

/// Never through a proxy: the environment may name one, and this server is local.
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .proxy(None)
        .build()
        .into()
}

/// The loopback address a viewer prints once it is listening.
pub fn address(line: &str) -> Option<String> {
    const HOST: &str = "http://127.0.0.1:";
    let start = line.find(HOST)?;
    let rest = &line[start + HOST.len()..];
    let port = rest.bytes().take_while(u8::is_ascii_digit).count();
    (port > 0).then(|| format!("{HOST}{}", &rest[..port]))
}

struct Load<'a> {
    binary: &'a Path,
    scratch: &'a Path,
    home: PathBuf,
    options: Options,
    checked_maps: u64,
    observed_windows: u64,
    peaks: Json,
}

impl Load<'_> {
    fn fixture(&self, name: &str) -> PathBuf {
        let path = self.scratch.join(name);
        if self.options.observe_inputs {
            path.join("input")
        } else {
            path
        }
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command.env("HOME", &self.home).env("DUI_OFFLINE", "1");
        command
    }

    fn observed<T>(
        &mut self,
        root: &Path,
        edit: Option<&Path>,
        run: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        if !self.options.observe_inputs {
            return run(self);
        }
        let result = watch::observe(root, edit, || run(self))?;
        self.observed_windows += 1;
        Ok(result)
    }

    fn map(
        &mut self,
        project: &Path,
        args: &[&str],
        profile: Option<&str>,
    ) -> Result<(PathBuf, f64)> {
        let before = snapshot(project, None)?;
        let stats = self
            .scratch
            .join(format!("rss-{}", profile.unwrap_or_default()));
        let mut command = if profile.is_some() {
            let mut command = self.command(Path::new("/usr/bin/time"));
            let format: &[&str] = if cfg!(target_os = "macos") {
                &["-l", "-o"]
            } else {
                &["-f", "%M", "-o"]
            };
            command.args(format).arg(&stats).arg(self.binary);
            command.env("LC_ALL", "C");
            command
        } else {
            self.command(self.binary)
        };
        command.arg("map").arg(project).args(args);
        let start = Instant::now();
        let output = process::run(&mut command, Duration::from_secs(120), 32 * 1024 * 1024)?;
        let elapsed = milliseconds(start.elapsed());
        match output.end {
            End::Exited(status) if status.success() => {}
            End::Exited(status) => {
                let error = String::from_utf8_lossy(&output.stderr);
                return Err(format!("dui map failed ({status}): {}", error.trim()).into());
            }
            End::TimedOut => return Err("dui map did not finish in 120 seconds".into()),
            End::TooLarge => return Err("dui map wrote more than 32 MiB".into()),
        }
        require(
            snapshot(project, None)? == before,
            "Map changed its input tree",
        )?;
        self.checked_maps += 1;
        if let Some(profile) = profile {
            let peak = map_peak(env::consts::OS, &fs::read_to_string(&stats)?)?;
            self.peaks.set(profile, peak);
        }
        let report = json::parse(&output.stdout)?;
        let output = report["output"].str().ok_or("Expected a map output")?;
        Ok((output.into(), elapsed))
    }

    fn scale(
        &mut self,
        (screens, items): (usize, usize),
        count: usize,
        profile: Option<&str>,
    ) -> Result<Vec<f64>> {
        let name = profile.map_or_else(|| format!("html-{screens}"), String::from);
        let root = self.fixture(&name);
        fs::create_dir_all(&root)?;
        let list = list(items);
        for page in 0..screens {
            write_page(&root, page, 0, &list)?;
        }
        let edited = root.join("view-0.html");
        let edit = (count > 1).then_some(edited.as_path());
        self.observed(&root, edit, |load| {
            let mut times = Vec::new();
            for run in 0..count {
                // Change the first page on every pass. An earlier archive can never
                // satisfy the next measurement by having the right totals alone.
                if run > 0 {
                    write_page(&root, 0, run, &list)?;
                }
                let (output, elapsed) = load.map(&root, &["--html-dir", "."], profile)?;
                verify(
                    &read(&output.join("source-model.json"))?,
                    screens,
                    items,
                    run,
                )?;
                times.push(elapsed);
            }
            Ok(times)
        })
    }

    fn reload(&self, archive: &Path, project: &Path) -> Result<Vec<f64>> {
        let file = project.join("src/Orders.tsx");
        let mut edits = Edits {
            original: snapshot(project, Some(&file))?,
            source: fs::read_to_string(&file)?,
            previous: fs::read_to_string(&file)?,
            expected: stamp(&file)?,
            project,
            file: &file,
        };
        let viewer = Viewer::open(
            self.command(self.binary)
                .arg("open")
                .arg(archive)
                .arg("--no-open"),
        )?;
        let result = edits.measure(&viewer);
        drop(viewer);
        // Also when a reload failed: a changed input explains it better.
        edits.unchanged("while the viewer was open")?;
        result
    }
}

/// Events for the edited file include the harness's own writes. Also check its
/// replacement and modification metadata across each reload and shutdown.
struct Edits<'a> {
    project: &'a Path,
    file: &'a Path,
    original: String,
    source: String,
    previous: String,
    expected: [i128; 7],
}

impl Edits<'_> {
    fn unchanged(&self, when: &str) -> Result {
        require(
            snapshot(self.project, Some(self.file))? == self.original,
            format!("Fixture changed {when}"),
        )?;
        require(
            fs::read_to_string(self.file)? == self.previous && stamp(self.file)? == self.expected,
            format!("Edited file changed {when}"),
        )
    }

    fn measure(&mut self, viewer: &Viewer) -> Result<Vec<f64>> {
        let agent = agent();
        let runs = viewer.get(&agent, "/archive/runs.json")?;
        let [run] = runs.items() else {
            return Err("Expected one archived run".into());
        };
        let key = run["key"].str().ok_or("Missing run key")?;
        let query = url::form_urlencoded::byte_serialize(key.as_bytes()).collect::<String>();
        let api = format!("/api/source-model?run={query}");
        let wait = |revision: Option<u64>| -> Result<Json> {
            let after = revision
                .map(|n| format!("&revision={n}"))
                .unwrap_or_default();
            let end = Instant::now() + Duration::from_secs(15);
            while Instant::now() < end {
                let hot = viewer.get(&agent, &format!("{api}{after}"))?;
                if hot["watch"]["status"].is("ready")
                    && let Some(next) = hot["revision"].count()
                    && revision.is_none_or(|revision| next > revision)
                {
                    return Ok(hot);
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err("Viewer did not publish the next revision".into())
        };
        let mut state = wait(None)?;
        let mut times = Vec::new();
        for run in 0..30 {
            let marker = format!("Bench-{run}-complete");
            let next = self
                .source
                .replacen(">Orders</h1>", &format!(">{marker}</h1>"), 1);
            require(next != self.source, "Missing fixture heading")?;
            self.unchanged("between reloads")?;
            fs::write(self.file, &next)?;
            self.previous = next;
            self.expected = stamp(self.file)?;
            let start = Instant::now();
            let before = state["revision"].count();
            state = wait(before)?;
            times.push(milliseconds(start.elapsed()));
            self.unchanged("during reload")?;
            let patch = &state["patch"];
            let files = &patch["changedFiles"];
            // One save makes one revision, whose patch starts at the one before.
            let revisions = format!(
                "save {run}, revision {} after {}, patch from {}",
                state["revision"].text(),
                before.map_or("none".into(), |n| n.to_string()),
                patch["baseRevision"].text(),
            );
            require(
                *files == Json::from(vec!["src/Orders.tsx"]),
                format!(
                    "Unexpected files in the revision: {} ({revisions})",
                    files.text()
                ),
            )?;
            require(
                patch["components"]["upsert"]
                    .text()
                    .contains(&format!("\"{marker}\"")),
                format!("Revision did not include the saved literal ({revisions})"),
            )?;
        }
        Ok(times)
    }
}

/// The processor this ran on, as the system names it.
fn machine() -> Result<String> {
    let name = if cfg!(target_os = "macos") {
        let output = Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()?;
        String::from_utf8(output.stdout)?
    } else {
        fs::read_to_string("/proc/cpuinfo")?
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.trim() == "model name")
            .map(|(_, value)| value.to_owned())
            .unwrap_or_default()
    };
    let name = name.trim();
    Ok(if name.is_empty() { "unknown" } else { name }.into())
}

fn platform() -> &'static str {
    match env::consts::OS {
        "macos" => "darwin",
        other => other,
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result {
    fs::create_dir_all(to)?;
    for (name, kind) in crate::files::list(from)? {
        let (from, to) = (from.join(&name), to.join(&name));
        if kind.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

pub fn measure(binary: &Path, binary_hash: &str, scale: Scale, options: Options) -> Result<Json> {
    require(
        (1..=1000).contains(&scale.repeats),
        "Expected between 1 and 1000 repeats",
    )?;
    require(
        hash_file(binary)? == binary_hash,
        "CLI differs from the replay inventory",
    )?;
    if options.map_rss {
        require(
            ["macos", "linux"].contains(&env::consts::OS),
            "Unsupported RSS platform",
        )?;
    }
    let scratch = tempfile::Builder::new().prefix("dui-load-").tempdir()?;
    let mut load = Load {
        binary,
        scratch: scratch.path(),
        home: scratch.path().join("home"),
        options,
        checked_maps: 0,
        observed_windows: 0,
        peaks: obj! {},
    };
    fs::create_dir(&load.home)?;
    let mut first_map = load.scale((10, 60), 1, None)?;
    let hundred = load.scale((100, 60), 1, None)?;
    let thousand = load.scale((scale.pages, 60), 1, None)?;
    let dense = load.scale((1, scale.items), 1, None)?;
    let project = load.fixture("project");
    let fixture = join(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/source-model/src",
    );
    copy_tree(&fixture, &project.join("src"))?;
    let (output, elapsed) = load.observed(&project, None, |load| {
        load.map(&project, &["--entry", "src/App.tsx"], None)
    })?;
    first_map.push(elapsed);
    let edited = project.join("src/Orders.tsx");
    let reloads = load.observed(&project, Some(&edited), |load| {
        load.reload(&output, &project)
    })?;
    let repeated = load.scale((2, 60), scale.repeats, None)?;
    if options.map_rss {
        // Separate fresh inputs keep the timer wrapper out of latency samples.
        for (size, name) in [
            ((10, 60), "tenPages"),
            ((100, 60), "hundredPages"),
            ((scale.pages, 60), "thousandPages"),
            ((1, scale.items), "densePage"),
        ] {
            load.scale(size, 1, Some(name))?;
        }
    }
    require(
        hash_file(binary)? == binary_hash,
        "CLI changed during measurement",
    )?;
    let benchmark = obj! {
        "platform" => platform(),
        "machine" => machine()?,
        "firstMapMs" => first_map,
        "hundredScreensMs" => hundred,
        "largeProjectScreens" => scale.pages,
        "elementsOnScreen" => scale.items,
        "reloadMs" => reloads,
        "missedUpdates" => 0.0,
        "runs" => repeated.len(),
        "crashes" => 0.0,
    };
    let windows = load.observed_windows;
    let watched = obj! { "observedWindows" => windows, "transientProbes" => windows * 2 };
    let workload = obj! {
        "binaryHash" => binary_hash,
        "thousandMs" => thousand,
        "denseMs" => dense,
        "repeatedMs" => repeated,
        "checkedMaps" => load.checked_maps,
        "inputWatch" => options.observe_inputs.then_some(watched),
        "mapRssBytes" => options.map_rss.then_some(load.peaks),
    };
    scratch.close()?;
    Ok(obj! { "benchmark" => benchmark, "workload" => workload })
}
