//! Compares one built app on the Rust DOM, on jsdom without dui and on the shipped worker.
use crate::compare::{Project, Screen, compare};
use crate::{Result, build, entry, profile};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, process::Stdio, time::Instant};

pub struct App {
    pub name: &'static str,
    pub screens: [(&'static str, Screen); 2],
}
/// The generic fixture of this repository, and a public dashboard that this repository does not
/// have: github.com/satnaing/shadcn-admin at e16c87f213a5ba5e45964e9b67c792105ec74d26.
pub const APPS: [App; 2] = [
    App {
        name: "large-router",
        screens: [
            (
                "first",
                Screen {
                    component: "src/pages/WorkspacePages.tsx#WorkspaceOverviewPage",
                    start: "https://dui.local/workspace",
                    click: None,
                    session: &[("remix-router-transitions", "{}")],
                },
            ),
            (
                "click",
                Screen {
                    component: "src/pages/OrdersPages.tsx#OrdersIndexPage",
                    start: "https://dui.local/workspace",
                    click: Some("@1.2.1.1.2.1.1.1.5"),
                    session: &[("remix-router-transitions", "{}")],
                },
            ),
        ],
    },
    App {
        name: "shadcn-admin",
        screens: [
            (
                "first",
                Screen {
                    component: "src/features/dashboard/index.tsx#Dashboard",
                    start: "https://dui.local/",
                    click: None,
                    session: &[],
                },
            ),
            (
                "click",
                Screen {
                    component: "src/features/tasks/index.tsx#Tasks",
                    start: "https://dui.local/",
                    click: Some("@1.2.1.2.2.2.1.2.1.2.2.1"),
                    session: &[],
                },
            ),
        ],
    },
];

/// The entry for jsdom alone, and the shipped worker's.
const BUNDLES: [&str; 2] = [
    "adapters/rust-dom-trial/bare-jsdom.mts",
    "adapters/browserless-execute/worker.mjs",
];
/// Takes the collections away that the worker forces before it measures its memory.
const UNFORCED: &str = "--import=data:text/javascript,import vm from\"node:vm\";const run=vm.runInNewContext;vm.runInNewContext=(code,...rest)=>code===\"gc\"?()=>{}:run(code,...rest)";

/// One JavaScript entry with all that it imports, as the build of dui does it for the shipped
/// worker. A profile needs the readable form.
fn bundle(entry: &str, out: &Path, readable: bool) -> Result {
    let mut esbuild = Command::new("node_modules/esbuild/bin/esbuild");
    if !readable {
        esbuild.args(["--minify-whitespace", "--minify-syntax"]);
    }
    let status = esbuild
        .arg(entry)
        .args(["--bundle", "--platform=node", "--format=esm", "--external:canvas"])
        .args(["--log-level=error", "--footer:js=//# sourceURL=dui-runtime"])
        .arg("--banner:js=import { createRequire as requireFrom } from \"node:module\"; const require = requireFrom(import.meta.url);")
        .arg(format!("--outfile={}", out.display()))
        .status()?;
    status.success().then_some(()).ok_or("esbuild failed")?;
    // jsdom looks for this file when it starts. No page here uses it.
    fs::write(out.with_file_name("xhr-sync-worker.js"), "")?;
    Ok(())
}

/// One cold process: milliseconds until it ends, milliseconds of processor time, peak MiB.
fn cold(mut node: Command, usage: &Path) -> Result<[f64; 3]> {
    node.stdout(Stdio::null()).stderr(Stdio::piped());
    let start = Instant::now();
    let done = node.output()?;
    let wall = start.elapsed().as_secs_f64() * 1e3;
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into());
    }
    let usage: Value = serde_json::from_slice(&fs::read(usage)?)?;
    let read = |name: &str| usage[name].as_f64().unwrap_or(f64::NAN);
    Ok([
        wall,
        (read("user") + read("system")) / 1e3,
        read("peak") / 1024.0,
    ])
}
fn elements(node: &Value) -> usize {
    let children = node["children"].as_array().into_iter().flatten();
    usize::from(node["kind"] == "element") + children.map(elements).sum::<usize>()
}
/// `median [first quartile–third quartile] smallest..largest`.
fn spread(mut values: Vec<f64>) -> String {
    values.sort_by(f64::total_cmp);
    let at = |part: f64| values[((values.len() - 1) as f64 * part).round() as usize];
    let [low, first, middle, third, high] = [0.0, 0.25, 0.5, 0.75, 1.0].map(at);
    format!("{middle:.0} [{first:.0}-{third:.0}] {low:.0}..{high:.0}")
}

/// Builds the trial, maps the project, compares the models and then the cold runs. `work` is a new
/// folder that keeps everything.
pub fn run(app: &App, dui: &Path, project: &Path, work: &Path, rounds: usize) -> Result {
    fs::create_dir_all(work)?;
    let [dui, project, work] = [dui, project, work].map(fs::canonicalize);
    let (dui, project, work) = (dui?, project?, work?);
    let root = project.join("dist");
    let home = work.join("home");
    fs::create_dir(&home).map_err(|_| "the work folder has an earlier run")?;
    let [wasm, bare] = ["dom.wasm", "bare.js"].map(|name| work.join(name));
    build(&wasm)?;
    let [bare_source, worker_source] = BUNDLES;
    bundle(bare_source, &bare, false)?;
    let readable = work.join("readable");
    fs::create_dir(&readable)?;
    let readable =
        [(bare_source, "jsdom.js"), (worker_source, "worker.js")].map(|(source, name)| {
            let out = readable.join(name);
            bundle(source, &out, true).map(|()| out)
        });
    let [bare_readable, worker_readable] = readable;
    let (bare_readable, worker_readable) = (bare_readable?, worker_readable?);
    let mapped = Command::new(&dui)
        .current_dir(&project)
        .env("HOME", &home)
        .args(["--offline", "map", "."])
        .output()?;
    let said: Value = serde_json::from_slice(&mapped.stdout)
        .map_err(|_| String::from_utf8_lossy(&mapped.stderr).into_owned())?;
    let map = Path::new(said["output"].as_str().ok_or("no map")?).join("source-model.json");
    let place = Project {
        dui: &dui,
        home: &home,
        map: &map,
        root: &root,
    };

    let load = || fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let node = Command::new("node").arg("--version").output()?.stdout;
    println!(
        "app {} | node {}",
        app.name,
        String::from_utf8_lossy(&node).trim()
    );
    let compared = std::thread::scope(|scope| {
        let (place, wasm, work) = (&place, &wasm, &work);
        let started = app.screens.each_ref().map(|(name, screen)| {
            scope.spawn(move || {
                compare(place, screen, wasm, &work.join(name)).map_err(|error| error.to_string())
            })
        });
        started.map(|one| {
            one.join()
                .unwrap_or_else(|_| Err("a comparison stopped".into()))
        })
    });
    for ((name, _), found) in app.screens.iter().zip(compared) {
        let found = found?;
        fs::write(
            work.join(format!("{name}-differences.txt")),
            found.join("\n"),
        )?;
        // One node more moves the number in the id of every later node.
        let ids = found.iter().filter(|line| line.contains("/id: ")).count();
        println!(
            "{name}: {ids} node ids differ, and {} other places",
            found.len() - ids
        );
    }
    for (name, screen) in &app.screens {
        let kept = work.join(name);
        let arguments: Vec<String> =
            serde_json::from_slice(&fs::read(kept.join("arguments.json"))?)?;
        let session: serde_json::Map<_, _> = screen
            .session
            .iter()
            .map(|(key, value)| ((*key).to_owned(), json!(value)))
            .collect();
        let session = Value::Object(session).to_string();
        let usage = work.join("usage.json");
        // The process tells its own use at its end. `maxRSS` would start at the size of this
        // program, so the peak comes from the kernel's count for the program that runs.
        let tell = format!(
            "--import=data:text/javascript,import{{readFileSync,writeFileSync}}from\"node:fs\";process.on(\"exit\",()=>writeFileSync({},JSON.stringify({{...process.cpuUsage(),peak:Number(/VmHWM:\\s*(\\d+)/.exec(readFileSync(\"/proc/self/status\"))[1])}})))",
            json!(usage)
        );
        let command = |kind: &str| {
            let mut node = Command::new("node");
            node.arg(&tell).current_dir(&work);
            match kind {
                "worker" => drop(node.args(&arguments)),
                "unforced" => drop(node.arg(UNFORCED).args(&arguments)),
                "node" => drop(node.args(["-e", "0"])),
                _ => {
                    let script = if kind == "rust" {
                        None
                    } else {
                        Some(bare.as_path())
                    };
                    entry(&mut node, script, &wasm, &root, screen.start);
                    node.arg(&session).arg(work.join(kind)).args(screen.click);
                }
            }
            node
        };
        let kinds = ["rust", "jsdom", "worker", "unforced", "node"];
        let mut all = kinds.map(|_| Vec::new());
        println!("{name}: load {}", load().trim());
        // The first round only fills the file cache.
        for round in 0..=rounds {
            for at in 0..kinds.len() {
                let at = if round % 2 == 0 {
                    at
                } else {
                    kinds.len() - 1 - at
                };
                let one = cold(command(kinds[at]), &usage)?;
                if round > 0 {
                    all[at].push(one);
                }
            }
        }
        for (kind, runs) in kinds.iter().zip(&all) {
            let column = |at: usize| spread(runs.iter().map(|run| run[at]).collect());
            let [wall, cpu, peak] = [0, 1, 2].map(column);
            println!(
                "{name} {kind}: {} runs | wall ms {wall} | cpu ms {cpu} | peak MiB {peak}",
                runs.len()
            );
        }
        // The profiles come from other processes, so that they do not change the times above.
        let mut parts = Vec::new();
        for (kind, script) in [("jsdom", &bare_readable), ("worker", &worker_readable)] {
            let folder = work.join(format!("{name}-{kind}-profile"));
            for _ in 0..3 {
                let mut node = Command::new("node");
                node.current_dir(&work)
                    .args(["--cpu-prof", "--cpu-prof-interval=500"]);
                node.arg("--cpu-prof-dir").arg(&folder);
                if kind == "worker" {
                    let shipped = kept.join("worker.js").display().to_string();
                    let arguments = arguments
                        .iter()
                        .map(|own| own.replace(&shipped, &script.display().to_string()));
                    node.args(arguments);
                } else {
                    entry(&mut node, Some(script), &wasm, &root, screen.start);
                    node.arg(&session)
                        .arg(work.join("profiled"))
                        .args(screen.click);
                }
                let done = node.output()?;
                let said = String::from_utf8_lossy(&done.stderr);
                done.status.success().then_some(()).ok_or(said)?;
            }
            parts.push(profile::areas(&folder, script, &root)?);
        }
        let names: std::collections::BTreeSet<_> =
            parts.iter().flat_map(|part| part.keys()).collect();
        for part in names {
            let of = |at: usize| parts[at].get(part).copied().unwrap_or_default();
            if of(0).max(of(1)) >= 1.0 {
                println!(
                    "{name} part: jsdom {:.0} ms, worker {:.0} ms: {part}",
                    of(0),
                    of(1)
                );
            }
        }
        let shown = |kind: &str| -> Result<Value> {
            let end = if screen.click.is_some() { ".click" } else { "" };
            Ok(serde_json::from_slice(&fs::read(
                work.join(format!("{kind}{end}")),
            )?)?)
        };
        let (rust, jsdom) = (shown("rust")?, shown("jsdom")?);
        let count = [&rust, &jsdom].map(|report| elements(&report["tree"]));
        println!(
            "{name}: elements rust {}, jsdom {} | crossings {} | load {}",
            count[0],
            count[1],
            rust["crossings"],
            load().trim()
        );
    }
    println!(
        "wasm bytes {} | cpus {}",
        fs::metadata(&wasm)?.len(),
        std::thread::available_parallelism()?
    );
    Ok(())
}
