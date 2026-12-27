//! An explicit reference comparison. The normal inventory command never
//! starts a browser. Both executions consume exactly the same compiled files.
use super::{Map, cases::Cases, digest, evidence, idl::Probe, records::text, reference};
use crate::Result;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env::consts,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

fn binary() -> Result<PathBuf> {
    // Cargo may put this profile in a non-default target directory.
    Ok(std::env::current_exe()?.with_file_name(format!("dui{}", consts::EXE_SUFFIX)))
}

pub(super) fn binary_hash() -> Result<String> {
    let mut file = fs::File::open(binary()?).map_err(|e| {
        format!("build dui alongside dui-check with the same Cargo target and profile: {e}")
    })?;
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn tool_version(name: &str) -> Option<String> {
    let out = Command::new(name)
        .arg("--version")
        .env_remove("NODE_OPTIONS")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8(out.stdout).ok()?.trim().to_owned())
}

pub(super) fn runtime_versions() -> Result<(String, String)> {
    // The product resolves its Node executable on PATH. Ask that host
    // directly for the V8 revision instead of inferring it from the major.
    let node = tool_version("node").ok_or("could not identify Node on PATH")?;
    let out = Command::new("node")
        .args(["--print", "process.versions.v8"])
        .env_remove("NODE_OPTIONS")
        .output()?;
    let v8 = String::from_utf8(out.stdout)?.trim().to_owned();
    if !out.status.success() || node.is_empty() || v8.is_empty() {
        return Err("could not identify runtime versions".into());
    }
    Ok((node, v8))
}

fn command(dir: &Path, args: &[&str]) -> Result<Command> {
    let mut child = Command::new(binary()?);
    // Map needs a private archive. Expansion takes explicit paths and can
    // omit HOME, which disables the separate executed-expansion cache.
    if args.first() == Some(&"expand") {
        child.env_remove("HOME");
    } else {
        child.env("HOME", dir.join("home"));
    }
    child
        .args(args)
        .env("DUI_REMOTE_CACHE", "")
        .env("DUI_OFFLINE", "1");
    Ok(child)
}

pub(super) fn cli(dir: &Path, name: &str, args: &[&str]) -> Result<Value> {
    let result = command(dir, args)?.output()?;
    fs::write(dir.join(format!("{name}.json")), &result.stdout)?;
    fs::write(dir.join(format!("{name}.log")), &result.stderr)?;
    if !result.status.success() {
        return Err(format!("dui {name} failed, see {}", dir.display()).into());
    }
    Ok(evidence::from_str(std::str::from_utf8(&result.stdout)?)?)
}

fn build(app: &Path, probes: &[Probe]) -> Result {
    let status = Command::new("cargo")
        .args([
            "build",
            "--release",
            "--locked",
            "--manifest-path",
            "fixtures/web-api/Cargo.toml",
            "--target",
            "wasm32-unknown-unknown",
            "--target-dir",
            "target/web-api-fixture",
        ])
        .status()?;
    if !status.success() {
        return Err("could not build the Rust Web API fixture".into());
    }
    let status = Command::new("wasm-bindgen")
        .args([
            "--target",
            "web",
            "--no-typescript",
            "--omit-default-module-path",
            "--out-name",
            "api",
            "--out-dir",
        ])
        .arg(app)
        .arg("target/web-api-fixture/wasm32-unknown-unknown/release/dui_web_api_fixture.wasm")
        .status()?;
    if !status.success() {
        return Err("could not generate WebAssembly bindings".into());
    }
    let bindings: Vec<_> = probes
        .iter()
        .map(|p| (&p.target.receiver, p.target.place, &p.target.name))
        .collect();
    // The bounded executor cannot fetch an arbitrary Wasm URL. Supply exactly
    // the compiled bytes to the generated loader in both environments.
    let bytes = fs::read(app.join("api_bg.wasm"))?;
    fs::write(
        app.join("start.js"),
        format!(
            "import {{initSync}} from './api.js';initSync({{module:new Uint8Array({})}});",
            serde_json::to_string(&bytes)?
        ),
    )?;
    let data = serde_json::to_string(&bindings)?.replace('<', "\\u003c");
    fs::write(
        app.join("index.html"),
        format!(
            r#"<!doctype html><html lang="en"><head><title>Web API observations</title><script type="application/json" id="bindings">{data}</script></head><body><main>pending</main><script type="module" src="./start.js"></script></body></html>"#
        ),
    )?;
    Ok(())
}

fn model_parts<'a>(node: &'a Value, parts: &mut Vec<&'a str>) {
    if node["kind"] == "text" {
        parts.extend(
            node["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["value"].as_str()),
        );
    }
    for child in node["children"].as_array().into_iter().flatten() {
        model_parts(child, parts);
    }
}

pub(super) fn decode<'a>(
    parts: impl Iterator<Item = &'a str>,
    count: usize,
    cases: &Cases,
) -> Result<Value> {
    let mut data = String::new();
    for (i, fragment) in parts.filter(|s| s.starts_with("DUI_")).enumerate() {
        let value = fragment
            .strip_prefix(&format!("DUI_{i:05}_"))
            .ok_or("missing or duplicate result fragment")?;
        data.push_str(value);
    }
    let observation = super::evidence::from_str(&data)?;
    let states = text(&observation, "exposure")?;
    if states.len() != count || !states.bytes().all(|v| b"RMFDBGSE".contains(&v)) {
        return Err("incomplete or unknown Window descriptor results".into());
    }
    let received = observation["behavior"]
        .as_object()
        .ok_or("missing Web API behavior observations")?;
    if received.len() != cases.len() || cases.keys().any(|id| !received.contains_key(id)) {
        return Err("observed case IDs do not match the Web API manifest".into());
    }
    Ok(observation)
}

fn unavailable(value: &Value) -> bool {
    value.is_null()
        || value.get("unavailable").is_some()
        || value
            .get("exception")
            .is_some_and(|v| v.as_str().is_none_or(str::is_empty))
}

// Keep absent and inaccessible receivers visible even when both sides agree.
// No equal descriptor or individual observation is a support verdict.
pub(super) fn compare(reference: &Value, actual: &Value, probes: &[Probe]) -> Result<Value> {
    for key in ["width", "height", "language", "secure", "origin"] {
        if reference[key].is_null() || reference[key] != actual[key] {
            return Err(
                format!("incomparable {key}: {} vs {}", reference[key], actual[key]).into(),
            );
        }
    }
    let mut pairs = Map::<String, usize>::new();
    let mut mismatches = Vec::new();
    let left = text(reference, "exposure")?;
    let right = text(actual, "exposure")?;
    if left.len() != probes.len() || right.len() != probes.len() {
        return Err("descriptor results do not match the inventory".into());
    }
    for (i, (a, b)) in left.chars().zip(right.chars()).enumerate() {
        *pairs.entry(format!("{a}{b}")).or_default() += 1;
        if a != b || matches!(a, 'R' | 'M' | 'E' | 'S') {
            mismatches.push(json!({"target":probes[i].target,"index":i,"reference":a,"dui":b}));
        }
    }
    let expected = reference["behavior"]
        .as_object()
        .ok_or("missing reference cases")?;
    let observed = actual["behavior"]
        .as_object()
        .ok_or("missing product cases")?;
    if expected.len() != observed.len() || expected.keys().any(|id| !observed.contains_key(id)) {
        return Err("reference and product behavior IDs do not match".into());
    }
    let mut differences = Map::new();
    let mut blocked = Vec::new();
    for (name, result) in expected {
        let value = &observed[name];
        let missing = unavailable(result) || unavailable(value);
        if missing {
            blocked.push(name);
        }
        if result != value || missing {
            differences.insert(name, json!({"reference":result,"dui":value}));
        }
    }
    let changed = left
        .bytes()
        .zip(right.bytes())
        .filter(|(a, b)| a != b)
        .count();
    Ok(json!({"descriptorPairs":pairs,"descriptorGaps":mismatches,
        "descriptorDifferences":changed,
        "descriptorInconclusiveEqual":mismatches.len()-changed,
        "behaviorCases":expected.len(),"behaviorGaps":differences,"behaviorUnavailable":blocked}))
}

pub(super) fn arg(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| "non-UTF-8 capture path".into())
}

pub(super) fn fixture(output: &Path, probes: &[Probe]) -> Result<Value> {
    let dir = output.canonicalize()?;
    let app = dir.join("app");
    build(&app, probes)?;
    let mut assets = Map::new();
    for name in ["index.html", "api_bg.wasm", "api.js", "start.js"] {
        assets.insert(name, digest(&fs::read(app.join(name))?));
    }
    let assets = serde_json::to_value(assets)?;
    fs::write(dir.join("assets.json"), serde_json::to_vec_pretty(&assets)?)?;
    Ok(assets)
}

pub(super) fn run(
    output: &Path,
    probes: &[Probe],
    cases: &Cases,
    imported: Option<&Path>,
) -> Result<Value> {
    let dir = output.canonicalize()?;
    let app = dir.join("app");
    let assets = fixture(&dir, probes)?;
    let external = imported.map(fs::read).transpose()?;
    let hash = binary_hash()?;
    let runtime = runtime_versions()?;
    let references = if let Some(bytes) = &external {
        let recorded = reference::recorded(bytes, &assets, probes.len(), cases)?;
        fs::write(dir.join("reference.json"), bytes)?;
        recorded
    } else {
        let capture = cli(
            &dir,
            "reference",
            &["map", arg(&app)?, "--build-dir", ".", "--capture"],
        )?;
        reference::chromium(&capture, probes.len(), cases)?
    };
    let host = json!({"os":consts::OS,"arch":consts::ARCH,
        "nodeOnPath":runtime.0,"v8":runtime.1,"rustc":tool_version("rustc"),
        "wasmBindgen":tool_version("wasm-bindgen")});
    let version = cli(&dir, "version", &["--version"])?;
    let map = cli(&dir, "map", &["map", arg(&app)?])?;
    let model = Path::new(text(&map, "output")?).join("source-model.json");
    let mut summaries = Map::new();
    for reference in references.observations {
        let width = reference["width"]
            .as_u64()
            .ok_or("missing viewport width")?;
        let height = reference["height"]
            .as_u64()
            .ok_or("missing viewport height")?;
        if width == 0 || height == 0 || summaries.contains_key(&width) {
            return Err("invalid or repeated reference viewport".into());
        }
        let expanded = dir.join(format!("model-{width}.json"));
        let report = dir.join(format!("execution-{width}.json"));
        let run = cli(
            &dir,
            &format!("expand-{width}"),
            &[
                "expand",
                arg(&model)?,
                "--component",
                "index.html#document",
                "--execute",
                "--execute-root",
                arg(&app)?,
                "--execute-route",
                "/",
                "--execute-base-url",
                &references.base,
                "--width",
                &width.to_string(),
                "--height",
                &height.to_string(),
                "--language",
                text(&reference, "language")?,
                "--execution-report",
                arg(&report)?,
                "--out",
                arg(&expanded)?,
            ],
        )?;
        if run["status"] != "ok" || run["execution"]["status"] != "executed" {
            return Err(format!("missing executed model at {width}").into());
        }
        let doc = evidence::from_str(&fs::read_to_string(expanded)?)?;
        let mut parts = Vec::new();
        model_parts(&doc["components"][0]["root"], &mut parts);
        let actual = decode(parts.into_iter(), probes.len(), cases)?;
        let diff = compare(&reference, &actual, probes)?;
        let evidence = evidence::from_str(&fs::read_to_string(report)?)?;
        let gaps = diff["behaviorGaps"]
            .as_object()
            .ok_or("missing comparison")?;
        summaries.insert(width,json!({"height":height,"language":reference["language"],"secure":reference["secure"],"origin":reference["origin"],
            "behaviorCases":diff["behaviorCases"],"behaviorGaps":gaps,"behaviorUnavailable":diff["behaviorUnavailable"],
            "descriptorPairs":diff["descriptorPairs"],
            "descriptorDifferences":diff["descriptorDifferences"],"descriptorInconclusiveEqual":diff["descriptorInconclusiveEqual"],
            "missingBrowserApis":evidence["missingBrowserApis"].as_array().map(Vec::len),
            "errors":evidence["errors"],"pending":evidence["network"]["pending"],"settled":evidence["settled"]}));
        let result = json!({"dui":actual,"reference":reference,"comparison":diff});
        fs::write(
            dir.join(format!("comparison-{width}.json")),
            serde_json::to_vec_pretty(&result)?,
        )?;
    }
    if summaries.is_empty() {
        return Err("empty reference run".into());
    }
    if binary_hash()? != hash || runtime_versions()? != runtime {
        return Err("dui or its runtime changed during Web API comparison".into());
    }
    let summary = json!({"dui":version,"duiSha256":hash,"host":host,"browser":references.browser,"assets":assets,"viewports":summaries,
        "referenceSource":if imported.is_some() { "recorded" } else { "capture" },
        "referenceSha256":digest(&fs::read(dir.join("reference.json"))?),
        "qualification":"blocked"});
    fs::write(
        dir.join("comparison.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    Ok(summary)
}

#[test]
fn offline_replay_cannot_reuse_a_cached_expansion() {
    use std::ffi::OsStr;
    let dir = Path::new("isolated");
    let expand = command(dir, &["expand", "--execute"]).expect("expand");
    let map = command(dir, &["map"]).expect("map");
    let checker = std::env::current_exe().expect("checker location");
    let cli = Path::new(expand.get_program());
    assert_eq!(cli.parent(), checker.parent());
    assert_eq!(cli.file_stem(), Some(OsStr::new("dui")));
    assert_eq!(expand.get_program(), map.get_program());
    let env = expand.get_envs().collect::<Map<_, _>>();
    assert_eq!(env.get(OsStr::new("HOME")), Some(&None));
    for process in [&expand, &map] {
        let env = process.get_envs().collect::<Map<_, _>>();
        assert_eq!(
            env.get(OsStr::new("DUI_REMOTE_CACHE")),
            Some(&Some(OsStr::new("")))
        );
        assert_eq!(
            env.get(OsStr::new("DUI_OFFLINE")),
            Some(&Some(OsStr::new("1")))
        );
    }
    let env = map.get_envs().collect::<Map<_, _>>();
    assert_eq!(
        env.get(OsStr::new("HOME")),
        Some(&Some(dir.join("home").as_os_str()))
    );
}
