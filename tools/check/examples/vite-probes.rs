//! Exercise the official compiler, the same Vite adapter as the CLI and the actual browser probe.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
fn output(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!(
            "{} failed ({})\n{}\n{}",
            cmd.get_program().to_string_lossy(),
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(out.stdout)
}

fn bundles(dir: &Path) -> Result<Vec<Vec<u8>>> {
    let mut files = Vec::new();
    for item in fs::read_dir(dir)? {
        let item = item?;
        if item.file_type()?.is_dir() {
            files.extend(bundles(&item.path())?);
        } else if item.file_type()?.is_file() {
            files.push(fs::read(item.path())?);
        }
    }
    Ok(files)
}

fn stage(dir: &Path) -> Result {
    let fixture = Path::new("fixtures/toggle");
    fs::create_dir(dir)?;
    for entry in fs::read_dir(fixture)? {
        let entry = entry?;
        if entry.file_name() == "dist" || entry.file_name() == "node_modules" {
            continue;
        }
        fs::copy(entry.path(), dir.join(entry.file_name()))?;
    }
    let modules = fixture.join("node_modules").canonicalize()?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(modules, dir.join("node_modules"))?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(modules, dir.join("node_modules"))?;
    fs::copy("scripts/fixtures/guards.tsx", dir.join("guards.tsx"))?;
    Ok(())
}

fn compile(out: &Path) -> Result {
    // discover.mts imports the emitted parser and resolver by their .mjs URLs.
    output(
        Command::new("node")
            .args([
                "node_modules/typescript/bin/tsc",
                "--project",
                "tsconfig.json",
                "--outDir",
            ])
            .arg(out),
    )?;
    for file in ["typescript-compiler-discovery.mjs", "vite/probe-helpers.ts"] {
        fs::copy(Path::new("adapters").join(file), out.join(file))?;
    }
    Ok(())
}
fn transform(dir: &Path, adapters: &Path, scan: &Value) -> Result {
    assert_eq!(scan["diagnostics"], json!([]));
    let facts = scan["facts"].as_array().ok_or("scan facts")?;
    assert!(facts.iter().any(|f| f["kind"] == "slot"));
    assert!(
        facts
            .iter()
            .any(|f| f["file"] == "guards.tsx" && f["kind"] == "branch")
    );
    let mut grouped: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for fact in facts {
        grouped
            .entry(fact["file"].as_str().ok_or("fact file")?)
            .or_default()
            .push(fact);
    }
    // Load the real Node module from the fixture's own package resolution context.
    let host = r#"import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {createRequire} from 'node:module';
const {instrument}=await import(pathToFileURL(process.argv[1]).href);
const vite=await import(pathToFileURL(createRequire(process.argv[2]).resolve('vite')).href);
const [source,facts]=JSON.parse(readFileSync(0,'utf8'));
process.stdout.write(instrument(source,facts,vite));"#;
    for (file, group) in grouped {
        let target = dir.join(file).canonicalize()?;
        if !target.starts_with(dir) || target.starts_with(dir.join("node_modules")) {
            return Err(format!("unexpected source {file}").into());
        }
        let mut child = Command::new("node")
            .args(["--input-type=module-typescript", "--eval", host])
            .arg(adapters.join("vite/instrument.mjs"))
            .arg(dir.join("package.json"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let source = fs::read_to_string(&target)?;
        child
            .stdin
            .take()
            .ok_or("adapter stdin")?
            .write_all(&serde_json::to_vec(&(source, group))?)?;
        let result = child.wait_with_output()?;
        if !result.status.success() {
            return Err(format!("instrument {file}: {}", result.status).into());
        }
        fs::write(target, result.stdout)?;
    }
    Ok(())
}
fn discovery(dir: &Path, adapters: &Path) -> Result {
    let rules = fs::read_to_string("rules/web.json")?;
    let discover = |profile: Value| -> Result<Value> {
        fs::write(dir.join("dui.json"), profile.to_string())?;
        Ok(serde_json::from_slice(&output(
            Command::new("node")
                .arg(adapters.join("vite/discover.mjs"))
                .arg(dir)
                .arg(&rules),
        )?)?)
    };
    let entry = discover(json!({}))?;
    assert_eq!(entry["path"], "/");
    assert_eq!(entry["screenDiscovery"]["mode"], "links");
    assert_eq!(entry["hasScreenAssertion"], false);
    assert_eq!(entry["widths"], json!([375, 1280]));
    fs::write(
        dir.join("routes.tsx"),
        r#"import { createFileRoute as route } from "@tanstack/react-router";
route("/_layout/books/$id")({component: Book});
route("/library/$")({component: Library});
const tabs = { new: "new", all: "all" } as const;
const link = `/library/${tabs[tab]}`;
route("/api")({server: {handlers: {}}});
route("/redirect")({beforeLoad: redirect});"#,
    )?;
    let open = discover(json!({}))?;
    let discovery = &open["screenDiscovery"];
    assert_eq!(
        discovery["unresolved"],
        json!(["/_layout/books/$id", "/library/$"])
    );
    let mut paths: Vec<_> = discovery["sources"]
        .as_object()
        .ok_or("sources")?
        .keys()
        .map(String::as_str)
        .collect();
    paths.sort();
    assert_eq!(paths, ["/library/all", "/library/new"]);
    let route = "/books/space%20here";
    let mapped = discover(
        json!({"routeParams":{"id":"space here"},"routeOptions":{(route):{"readySelector":"article h1"}}}),
    )?;
    assert_eq!(mapped["path"], route);
    assert_eq!(mapped["screenDiscovery"]["sources"][route], "routes.tsx");
    assert_eq!(mapped["hasScreenAssertion"], true);
    assert_eq!(mapped["scenarios"][0]["hasScreenAssertion"], false);
    assert_eq!(mapped["screenDiscovery"]["parseFailures"], json!([]));
    Ok(())
}
fn main() -> Result {
    let binary = env::args_os()
        .nth(1)
        .or_else(|| env::var_os("DUI_BIN"))
        .map(PathBuf::from)
        .unwrap_or(
            env::current_exe()?
                .parent()
                .and_then(Path::parent)
                .ok_or("Cargo example location")?
                .join(format!("dui{}", env::consts::EXE_SUFFIX)),
        );
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let dir = root.join("app");
    let adapters = root.join("adapters");
    stage(&dir)?;
    compile(&adapters)?;
    let tool = |name: &str, args: &[&str]| {
        output(
            Command::new(dir.join("node_modules/.bin").join(name))
                .args(args)
                .current_dir(&dir),
        )
    };
    let build = || -> Result<Vec<Vec<u8>>> {
        tool("vite", &["build"])?;
        bundles(&dir.join("dist"))
    };
    let clean = build()?;
    assert!(
        !clean.is_empty()
            && clean
                .iter()
                .all(|file| !file.windows(5).any(|s| s == b"__dui")),
        "production bundle contains a probe or is empty"
    );
    let scan = output(
        Command::new(binary)
            .arg("scan")
            .arg(&dir)
            .arg(dir.join("dui.json")),
    )?;
    transform(&dir, &adapters, &serde_json::from_slice(&scan)?)?;
    tool("tsc", &["--project", "tsconfig.json", "--noEmit"])?;
    let probe = b"__duiProbe";
    assert!(
        build()?
            .iter()
            .any(|file| file.windows(probe.len()).any(|s| s == probe)),
        "development bundle lost its probes"
    );
    discovery(&dir, &adapters)?;
    println!("Clean production build, instrumented Vite build and route discovery passed.");
    Ok(())
}

#[test]
fn only_first_poll_delays_capture() -> Result {
    use std::fmt::Write;
    // The Node VM hosts the actual esbuild output. Rust emits each timed call
    // and checks all observations, including the unrelated callback at 1200 ms.
    let mut host = String::from(
        r#"import {runInNewContext} from 'node:vm';
import {transformSync} from 'esbuild';
import {readFileSync} from 'node:fs';
const {code}=transformSync(readFileSync('adapters/browser/runtime.ts','utf8'),{loader:'ts'});
let now=0;
const callbacks=[];
const page={performance:{now:()=>now},setTimeout:(fn,delay)=>callbacks.push(fn)};
const probe=runInNewContext(code+'\n__duiRuntime.install({}); __duiProbe;',page);
let extra=()=>{};
function poll(){page.setTimeout(poll,400); extra();}
poll();
const samples=[probe.pendingTimers()];
"#,
    );
    let cases = [(400, 0), (800, 0), (1200, 1)];
    for (time, _) in cases {
        if time == 1200 {
            host.push_str("extra=()=>page.setTimeout(()=>{},50);\n");
        }
        writeln!(
            host,
            "now={time}; callbacks.shift()(); samples.push(probe.pendingTimers());"
        )?;
    }
    host.push_str("console.log(JSON.stringify(samples))");
    let samples: Vec<u64> = serde_json::from_slice(&output(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args(["--input-type=module-typescript", "--eval", &host]),
    )?)?;
    assert_eq!(samples.len(), 4);
    assert_eq!(samples[0], 1);
    for (value, (time, expected)) in samples[1..].iter().zip(cases) {
        assert_eq!(*value, expected, "pending timers after {time} ms");
    }
    Ok(())
}
