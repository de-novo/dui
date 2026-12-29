//! Measure from a finished source save to the changed model of the running viewer server. The
//! time excludes browser paint, the application's build and the server's start.
use super::{
    Case, Command, Path, PathBuf, Result, Value, array, copy, env, fs, json, output, path, string,
    viewer::{self, Running},
};
use std::{
    ffi::OsString,
    fs::File,
    thread::sleep,
    time::{Duration, Instant},
};

const TIMER: &str = "completion of each controlled source file write until the changed in-memory model revision was visible from /api/source-model; excludes browser paint, app rebuild, and server startup";
const ORDERS: &str = "src/Orders.tsx";

/// A viewer server and the model API of its only run.
struct Server {
    _running: Running,
    url: String,
    api: String,
    shell: &'static str,
}
impl Server {
    fn start(command: &mut Command, limit: Duration) -> Result<Self> {
        let (running, url) = viewer::start(command, limit)?;
        let shell = viewer::shell(&url)?;
        let runs = viewer::read(&format!("{url}/archive/runs.json"))?;
        let run = runs[0]["key"].as_str().filter(|key| !key.is_empty());
        let run = run.ok_or("missing run key")?;
        let api = format!("{url}/api/source-model?{}", viewer::query(&[("run", run)]));
        Ok(Self {
            _running: running,
            url,
            api,
            shell,
        })
    }
    fn latest(&self) -> Result<Value> {
        viewer::read(&self.api)
    }
    fn since(&self, revision: i64) -> Result<Value> {
        viewer::read(&format!("{}&revision={revision}", self.api))
    }
    /// The same page is served after the model changed.
    fn same_shell(&self) -> Result {
        assert_eq!(viewer::shell(&self.url)?, self.shell);
        Ok(())
    }
}
fn number(hot: &Value, key: &str) -> Result<i64> {
    hot[key]
        .as_i64()
        .ok_or_else(|| format!("missing {key}: {hot}").into())
}
fn revision(hot: &Value) -> Result<i64> {
    number(hot, "revision")
}
/// Read until the reply is accepted.
fn poll(
    limit: Duration,
    pause: Duration,
    what: &str,
    mut read: impl FnMut() -> Result<Value>,
    accept: impl Fn(&Value) -> Result<bool>,
) -> Result<Value> {
    let start = Instant::now();
    loop {
        let hot = read()?;
        if accept(&hot)? {
            return Ok(hot);
        }
        ensure!(start.elapsed() <= limit, "{what}: {}", hot["watch"]);
        sleep(pause);
    }
}
fn ready(hot: &Value) -> Result<bool> {
    Ok(hot["watch"]["status"] == "ready")
}

/// Times in milliseconds, with one decimal.
fn times(samples: &[Duration]) -> Result<Value> {
    let mut sorted: Vec<_> = samples
        .iter()
        .map(|time| (time.as_secs_f64() * 10_000.0).round() / 10.0)
        .collect();
    sorted.sort_by(f64::total_cmp);
    let percentile = |part: usize| {
        let rank = (part * sorted.len()).div_ceil(100).max(1);
        sorted.get(rank - 1).copied().ok_or("no samples")
    };
    Ok(json!({
        "samplesMs": sorted,
        "medianMs": percentile(50)?,
        "p95Ms": percentile(95)?,
        "maxMs": percentile(100)?,
    }))
}
fn summary(server: &Server, samples: &[Duration]) -> Result<Value> {
    let mut result = times(samples)?;
    result["ok"] = json!(true);
    result["viewer"] = json!(server.shell);
    result["timer"] = json!(TIMER);
    Ok(result)
}

fn has(list: &Value, item: &str) -> bool {
    list.as_array()
        .is_some_and(|all| all.contains(&json!(item)))
}
fn changed(limit: Duration, server: &Server, last: i64) -> Result<Value> {
    poll(
        limit,
        Duration::from_millis(8),
        &format!("no revision after {last}"),
        || server.latest(),
        |hot| Ok(revision(hot)? > last),
    )
}

/// Ten saves, an added and a removed file, and source that does not parse for a while.
pub(super) fn check(c: &Case) -> Result<Value> {
    copy(&env::current_dir()?.join("fixtures/source-model"), &c.site)?;
    let mapped = c.run(&["map", path(&c.site), "--entry", "src/App.tsx"])?;
    let archive = string(&mapped["output"]);
    let saved = |name: &str| fs::read(Path::new(archive).join(name));
    let files = ["source-model.json", "graph.json", "report.json"];
    let server = Server::start(
        &mut c.command(&[], &["open", archive, "--no-open"]),
        Duration::from_secs(5),
    )?;
    let before = files.map(|name| (name, saved(name)));
    let hot = poll(
        Duration::from_secs(5),
        Duration::from_millis(20),
        "the watcher is not ready",
        || server.latest(),
        ready,
    )?;
    let first = revision(&hot)?;
    let unchanged = server.since(first)?;
    assert_eq!(unchanged["kind"], "unchanged");
    for key in ["model", "graph"] {
        assert!(unchanged.get(key).is_none(), "unexpected {key}");
    }
    let orders = c.site.join(ORDERS);
    let original = fs::read_to_string(&orders)?;
    let (last, samples) = saves(&server, &orders, &original, first)?;
    let last = files_change(&server, c, &orders, &original, last)?;
    invalid_source(&server, &orders, &original, last)?;
    for (name, bytes) in before {
        assert_eq!(saved(name)?, bytes?, "{name} changed");
    }
    server.same_shell()?;
    summary(&server, &samples)
}

fn saves(
    server: &Server,
    orders: &Path,
    original: &str,
    first: i64,
) -> Result<(i64, Vec<Duration>)> {
    let mut last = first;
    let mut samples = Vec::new();
    for index in 0..10 {
        let marker = format!("Orders hot {index}");
        let source = original.replacen(">Orders</h1>", &format!(">{marker}</h1>"), 1);
        assert_ne!(source, original);
        if index == 0 {
            // An editor can truncate a file before it writes it.
            fs::write(orders, "")?;
            sleep(Duration::from_millis(8));
        }
        fs::write(orders, source)?;
        let written = Instant::now();
        let hot = changed(Duration::from_secs(3), server, last)?;
        samples.push(written.elapsed());
        last += 1;
        assert_eq!(revision(&hot)?, last);
        let patch = &hot["patch"];
        let text = json!(marker).to_string();
        let shown = |components: &Value| components.to_string().contains(&text);
        assert!(shown(&patch["components"]["upsert"]), "{patch}");
        for key in ["parsedFiles", "changedFiles"] {
            assert_eq!(patch[key], json!([ORDERS]), "{key}");
        }
        assert!(has(&patch["affectedScreens"], "route:/"), "{patch}");
        assert!(
            !has(&patch["affectedScreens"], "route:/settings"),
            "{patch}"
        );
        let delta = server.since(first)?;
        match index {
            0 => {
                assert_eq!(delta["kind"], "patch");
                assert_eq!(delta["patch"]["baseRevision"], first);
                assert!(delta.get("model").is_none());
            }
            // A reader that missed a revision gets the whole model.
            1 => {
                assert_eq!(delta["kind"], "snapshot");
                assert_eq!(delta["patch"]["baseRevision"], first + 1);
                for key in ["nodes", "edges"] {
                    assert!(delta["graph"][key].is_array(), "missing {key}");
                }
                assert!(shown(&delta["model"]["components"]));
            }
            _ => {}
        }
    }
    Ok((last, samples))
}

/// A new import adds its file to the model, and removing both takes it out again.
fn files_change(
    server: &Server,
    c: &Case,
    orders: &Path,
    original: &str,
    last: i64,
) -> Result<i64> {
    let added = c.site.join("src/format.ts");
    fs::write(
        &added,
        "export const formatMoney = (n: number) => `$${n}`;\n",
    )?;
    let import = r#"import { useOrders } from "./api";"#;
    let source = original
        .replacen(
            import,
            &format!("{import}\nimport {{ formatMoney }} from \"./format\";"),
            1,
        )
        .replacen(">Orders</h1>", ">{formatMoney(2481)}</h1>", 1);
    fs::write(orders, source)?;
    let hot = changed(Duration::from_secs(3), server, last)?;
    let patch = &hot["patch"];
    let files = array(&patch["files"]["upsert"]);
    assert!(
        files.iter().any(|file| file["path"] == "src/format.ts"),
        "{patch}"
    );
    assert!(has(&patch["parsedFiles"], "src/format.ts"), "{patch}");

    fs::write(orders, original)?;
    fs::remove_file(added)?;
    let hot = changed(Duration::from_secs(3), server, revision(&hot)?)?;
    let removed = &hot["patch"]["files"]["remove"];
    assert!(has(removed, "src/format.ts"), "{removed}");
    revision(&hot)
}

fn invalid_source(server: &Server, orders: &Path, original: &str, last: i64) -> Result {
    let status = |hot: &Value| number(hot, "statusRevision");
    let before = status(&server.latest()?)?;
    fs::write(orders, "export function Orders( { return <main>")?;
    let hot = poll(
        Duration::from_millis(1600),
        Duration::from_millis(20),
        "invalid source was not observed",
        || server.latest(),
        |hot| Ok(revision(hot)? > last || status(hot)? > before),
    )?;
    let observed = revision(&hot)?;
    fs::write(orders, original)?;
    // A parse error may change only the status. The valid save is then compared with the last
    // valid revision.
    let limit = Duration::from_secs(4);
    let hot = changed(limit, server, observed).or_else(|_| changed(limit, server, last))?;
    assert_eq!(hot["watch"]["status"], "ready");
    let errors = hot["patch"]["diagnostics"].as_array();
    assert!(
        errors
            .into_iter()
            .flatten()
            .all(|item| item["code"] != "parse-error"),
        "{}",
        hot["patch"]["diagnostics"]
    );
    Ok(())
}

/// Saves the original source again however the measurement ends.
struct Restore<'a> {
    file: &'a Path,
    source: &'a str,
}
impl Drop for Restore<'_> {
    fn drop(&mut self) {
        if let Err(error) = fs::write(self.file, self.source) {
            eprintln!("cannot restore {}: {error}", self.file.display());
        }
    }
}

struct Options(Vec<(String, String)>);
impl Options {
    fn read(args: &[OsString]) -> Result<Self> {
        const NAMES: [&str; 9] = [
            "--archive",
            "--binary",
            "--edit-file",
            "--entry",
            "--home",
            "--project",
            "--saves",
            "--stderr-file",
            "--token",
        ];
        let mut options = Vec::new();
        for pair in args.chunks(2) {
            let [name, value] = pair else {
                return Err(format!("missing value for {pair:?}").into());
            };
            let name = name.to_str().ok_or("expected UTF-8 options")?;
            let value = value.to_str().ok_or("expected UTF-8 options")?;
            ensure!(NAMES.contains(&name), "unknown option {name}");
            options.push((name.to_owned(), value.to_owned()));
        }
        Ok(Self(options))
    }
    fn get(&self, name: &str) -> Option<&str> {
        let found = self.0.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }
    fn required(&self, name: &str) -> Result<&str> {
        self.get(name)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("{name} is required").into())
    }
    fn file(&self, name: &str) -> Result<Option<PathBuf>> {
        Ok(self.get(name).map(std::path::absolute).transpose()?)
    }
}

/// The source with a numbered marker after the token, without the marker of an earlier save.
fn mark(source: &str, token: &str, index: u32) -> Result<String> {
    let clean = regex::Regex::new(r" hot-reload-\d+")?.replace_all(source, "");
    let next = clean.replacen(token, &format!("{token} hot-reload-{index}"), 1);
    ensure!(next != source, "the edit does not change the source");
    Ok(next)
}

/// Measure the saves of any mapped project.
pub(super) fn project(args: &[OsString]) -> Result<Value> {
    let options = Options::read(args)?;
    let binary = std::path::absolute(options.required("--binary")?)?;
    let project = std::path::absolute(options.required("--project")?)?;
    let entry = options.required("--entry")?;
    let edited = options.required("--edit-file")?;
    let token = options.required("--token")?;
    let saves: u32 = options.get("--saves").unwrap_or("10").parse()?;
    let home = options
        .file("--home")?
        .unwrap_or_else(|| project.join(".dui-hot-home"));
    fs::create_dir_all(&home)?;
    let dui = || {
        let mut command = Command::new(&binary);
        command.env("HOME", &home);
        command
    };
    let archive = match options.file("--archive")? {
        Some(archive) => path(&archive).to_owned(),
        None => {
            let text = output(dui().args(["map", path(&project), "--entry", entry]))?;
            let report: Value = serde_json::from_str(&text)?;
            string(&report["output"]).to_owned()
        }
    };
    let mut command = dui();
    command.args(["open", &archive, "--no-open"]);
    if let Some(log) = options.file("--stderr-file")? {
        command.stderr(File::create(log)?);
    }
    let server = Server::start(&mut command, Duration::from_secs(10))?;
    let hot = poll(
        Duration::from_secs(300),
        Duration::from_millis(100),
        "the watcher is not ready",
        || server.since(0),
        ready,
    )?;
    let mut last = revision(&hot)?;
    let file = project.join(edited);
    let original = fs::read_to_string(&file)?;
    ensure!(original.contains(token), "{edited} has no {token:?}");
    let mut samples = Vec::new();
    let mut parsed = Vec::new();
    {
        let _restore = Restore {
            file: &file,
            source: &original,
        };
        for index in 0..saves {
            fs::write(&file, mark(&fs::read_to_string(&file)?, token, index)?)?;
            let written = Instant::now();
            let hot = poll(
                Duration::from_secs(30),
                Duration::from_millis(8),
                &format!("no revision after {last}"),
                || server.since(last),
                |hot| Ok(revision(hot)? > last),
            )?;
            samples.push(written.elapsed());
            let files = hot["patch"].get("parsedFiles").cloned();
            parsed.push(files.unwrap_or_else(|| json!([])));
            last = revision(&hot)?;
        }
    }
    server.same_shell()?;
    let mut result = summary(&server, &samples)?;
    result["parsedFiles"] = json!(parsed);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let samples: Vec<_> = (1..=10).rev().map(Duration::from_millis).collect();
        let found = times(&samples).expect("times");
        assert_eq!(found["medianMs"], 5.0);
        assert_eq!(found["p95Ms"], 10.0);
        assert_eq!(found["maxMs"], 10.0);
        assert_eq!(found["samplesMs"][0], 1.0);
        assert!(times(&[]).is_err());
    }

    #[test]
    fn each_save_replaces_the_earlier_marker() {
        let first = mark("<h1>Orders</h1>", ">Orders", 0).expect("edit");
        assert_eq!(first, "<h1>Orders hot-reload-0</h1>");
        let second = mark(&first, ">Orders", 1).expect("edit");
        assert_eq!(second, "<h1>Orders hot-reload-1</h1>");
        assert!(mark("<h1>Home</h1>", ">Orders", 0).is_err());
    }

    #[test]
    fn options_need_known_names_and_values() {
        let read =
            |args: &[&str]| Options::read(&args.iter().map(OsString::from).collect::<Vec<_>>());
        let options = read(&["--saves", "3"]).expect("options");
        assert_eq!(options.get("--saves"), Some("3"));
        assert!(options.required("--binary").is_err());
        assert!(read(&["--save", "3"]).is_err());
        assert!(read(&["--saves"]).is_err());
    }
}
