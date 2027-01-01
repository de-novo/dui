//! Check the committed page objects of the browserless worker, or regenerate them with --write.
//! With --test, run pages against a build that can fail on purpose.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

#[path = "wasm_bindings/mod.rs"]
mod wasm_bindings;

use base64::{Engine, engine::general_purpose::STANDARD};
use std::{collections::BTreeMap, env, error::Error, fs, path::Path, process::Command};
use wasm_bindings::{BINDGEN, RUSTC, generate, read, repository};

const HEAD: &str =
    "// Generated from `src` by `page-objects`. Do not edit.\n/* oxlint-disable */\n";

fn main() -> Result<(), Box<dyn Error>> {
    let (write, checks) = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => (false, false),
        [flag] if flag == "--write" => (true, false),
        [flag] if flag == "--test" => (false, true),
        _ => return Err("usage: page-objects [--write | --test]".into()),
    };
    let source = repository()?.join("adapters/browserless-execute/page");
    let scratch = tempfile::tempdir()?;
    let features: &[&str] = if checks { &["checks"] } else { &[] };
    generate(
        &source,
        "dui_page_objects",
        "bindings",
        features,
        scratch.path(),
    )?;
    let (glue, wasm) = read(scratch.path(), "bindings")?;
    let module = serde_json::to_string_pretty(&serde_json::json!({
        "rustc": RUSTC, "bindgen": BINDGEN, "wasm": STANDARD.encode(wasm),
    }))?;
    let files = [
        ("bindings.js", format!("{HEAD}{glue}")),
        ("compiled.json", format!("{module}\n")),
    ];
    if checks {
        return exercise(scratch.path(), &files);
    }
    for (name, content) in files {
        let file = source.join(name);
        if write {
            fs::write(file, content)?;
        } else if fs::read_to_string(&file)? != content {
            return Err(format!(
                "{} changed. Run cargo run --locked -p dui-check --example page-objects -- --write",
                file.display()
            )
            .into());
        }
    }
    Ok(())
}

/// Runs pages in a copy of the worker with the build that can fail.
fn exercise(scratch: &Path, files: &[(&str, String)]) -> Result<(), Box<dyn Error>> {
    let repo = repository()?;
    for folder in ["adapters/browserless-execute", "rules"] {
        copy(&repo.join(folder), &scratch.join(folder))?;
    }
    std::os::unix::fs::symlink(repo.join("node_modules"), scratch.join("node_modules"))?;
    for (name, content) in files {
        let page = scratch.join("adapters/browserless-execute/page");
        fs::write(page.join(name), content)?;
    }
    let lost = "a call from the page did not come back";
    for (way, reason) in [
        ("panics", "a rule of ours failed"),
        ("borrowsTwice", "RefCell already borrowed"),
        ("traps", lost),
        ("overflows", lost),
        ("exhausts", lost),
        ("trapsLater", "a trap: "),
        ("trapsInPromise", "a trap: "),
    ] {
        // The page catches what it can, and must not go on with it.
        let script =
            format!("try {{ {way}(Function.prototype) }} catch {{}} document.title = 'on'");
        let report = run(scratch, &script)?;
        let failure = &report["failure"];
        let named = failure["error"]["message"]
            .as_str()
            .is_some_and(|text| text.contains(reason));
        if failure["code"] != "host-code-failed" || !named {
            return Err(format!("{way} ended with {failure}").into());
        }
        println!("ok {way}");
    }
    // A request whose handlers refer to it goes with the page's last use of it. The second page
    // holds each one in Rust, which shows that the count can see a leak.
    for (hold, alive) in [("", "0"), ("holds(request);", "500")] {
        let report = run(scratch, &COLLECT.replace("HOLD", hold))?;
        let html = report["html"].as_str().unwrap_or_default();
        if !html.contains(&format!("<title>{alive}</title>")) {
            return Err(format!("expected {alive} requests to stay: {html}").into());
        }
        println!("ok {alive} of 500 requests stay");
    }
    // Only calls of the page nest in this module. Half of its stack stays free at the deepest place.
    let title = title_of(&run(scratch, NEST)?)?;
    let nested: BTreeMap<String, (u32, f64)> = serde_json::from_str(&title)?;
    for (way, (depth, left)) in &nested {
        if *depth < 50 || *left < 65_536.0 {
            return Err(format!("{way} leaves {left} bytes at a depth of {depth}").into());
        }
        println!("ok {way} leaves {left} bytes at a depth of {depth}");
    }
    // The page can use up the engine's stack at any place inside of a call. It gets the error, and the
    // next request works.
    for script in [USED_UP, USED_UP_BY_FETCH] {
        let title = title_of(&run(scratch, &script.replace("DEEPEST", DEEPEST))?)?;
        let ended: BTreeMap<String, (u32, u32, u32)> = serde_json::from_str(&title)?;
        for (way, (refused, worked, open)) in &ended {
            if *refused < 50 || *worked < 50 || *open != 0 {
                return Err(format!(
                    "{way} was refused {refused} times, worked {worked} times and left {open} open"
                )
                .into());
            }
            println!("ok {way} with a used up stack");
        }
    }
    for (name, script) in [
        ("nested", DEEP),
        ("large", LARGE),
        ("nested fetch", DEEP_FETCH),
        ("large fetch", LARGE_FETCH),
    ] {
        let title = title_of(&run(scratch, script)?)?;
        if title != "whole" {
            return Err(format!("a {name} answer: {title}").into());
        }
        println!("ok a {name} answer");
    }
    Ok(())
}

fn title_of(report: &serde_json::Value) -> Result<String, Box<dyn Error>> {
    let html = report["html"]
        .as_str()
        .ok_or_else(|| report["failure"].to_string())?;
    let title = html
        .split("<title>")
        .nth(1)
        .and_then(|rest| rest.split("</title>").next());
    Ok(title.ok_or("no title")?.to_owned())
}

const NEST: &str = r#"
const request = () => { const it = new XMLHttpRequest(); it.open("POST", "data.json"); return it; };
const value = (again) => ({ toString() { again(); return "x"; }, valueOf() { again(); return 1; } });
const ways = {
  open: (again) => new XMLHttpRequest().open("GET", value(again)),
  header: (again) => request().setRequestHeader("a", value(again)),
  timeout: (again) => { request().timeout = value(again); },
  type: (again) => { request().responseType = value(again); },
  state: (again) => {
    const it = new XMLHttpRequest();
    it.onreadystatechange = again;
    it.open("GET", "x");
  },
  send: (again) => { const it = request(); it.onloadstart = again; it.send("{}"); },
  upload: (again) => { const it = request(); it.upload.onloadstart = again; it.send("{}"); },
  abort: (again) => { const it = request(); it.send("{}"); it.onabort = again; it.abort(); },
};
for (const part of ["method", "headers", "body", "signal"]) {
  ways["fetch " + part] = (again) => {
    const init = { method: "POST", body: "{}", get [part]() { again(); } };
    fetch("data.json", init).catch(() => {});
  };
}
// `fetch` reads the headers in a later turn too. Nesting there would never end.
let nesting = true;
const seen = {};
for (const [name, way] of Object.entries(ways)) {
  let depth = 0;
  seen[name] = [0, Infinity];
  const again = () => {
    if (!nesting) return;
    seen[name][0] = Math.max(seen[name][0], ++depth);
    try { seen[name][1] = Math.min(seen[name][1], stackLeft()); } catch {}
    try { way(again); } catch {} finally { depth--; }
  };
  again();
}
nesting = false;
document.title = JSON.stringify(seen);
"#;

const DEEPEST: &str = r"
let deepest = 0;
const count = () => { deepest++; count(); };
try { count(); } catch {}
const at = (depth, run) => { if (depth) { at(depth - 1, run); return 0; } run(); };
";

const USED_UP: &str = r#"
const open = (method, ...more) => {
  const it = new XMLHttpRequest();
  it.open(method, "data.json", ...more);
  return it;
};
const ways = {
  open: () => open("GET"),
  send: () => { const it = open("GET"); it.onloadstart = () => {}; it.send(); },
  post: () => {
    const it = open("POST");
    it.setRequestHeader("a", "b");
    it.upload.onloadstart = () => {};
    it.send('{"query":"{a}"}');
    it.abort();
  },
  wait: () => { const it = open("GET", false); it.send(); it.getAllResponseHeaders(); },
  refuse: () => {
    try { new XMLHttpRequest().send(); } catch (error) {
      if (!(error instanceof DOMException)) throw error;
    }
  },
};
DEEPEST
const ended = {};
for (const [name, way] of Object.entries(ways)) {
  const [refused, worked] = [0, 1];
  ended[name] = [0, 0, 0];
  for (let depth = deepest; depth > 0 && ended[name][worked] < 50; depth -= 2) {
    try { at(depth, way); ended[name][worked]++; } catch { ended[name][refused]++; }
  }
}
const last = open("GET");
last.onload = () => { document.title = JSON.stringify(ended); };
last.send();
"#;

const USED_UP_BY_FETCH: &str = r#"
DEEPEST
// Nothing answers the POST. Its end is the signal.
const end = new AbortController();
const { signal } = end;
const ways = {
  text: () => fetch("data.json"),
  request: () => fetch(new Request("data.json")),
  post: () => fetch("data.json", { method: "POST", signal, body: '{"query":"{a}"}' }),
  data: () => fetch("data:,a"),
  signal: () => fetch("data.json", { signal: new AbortController().signal }),
};
const ended = {};
for (const [name, way] of Object.entries(ways)) {
  const now = ended[name] = [0, 0, 0];
  let calls = 0;
  for (let depth = deepest; depth > 0 && calls < 100; depth -= 2) {
    let answer;
    try { at(depth, () => { answer = way(); }); } catch { now[0]++; continue; }
    calls++;
    now[2]++;
    const settled = (error) => { now[!error || error.name === "AbortError" ? 1 : 0]++; now[2]--; };
    answer.then(() => settled(), settled);
  }
}
setTimeout(async () => {
  end.abort();
  await fetch("data.json");
  document.title = JSON.stringify(ended);
}, 50);
"#;

const DEEP: &str = r#"
const text = "[".repeat(200000) + "]".repeat(200000);
const depth = (value) => { let n = 0; for (; value; value = value[0]) n++; return n; };
const body = new XMLHttpRequest();
body.open("POST", "/graphql");
body.send('{"query":"{a}","variables":{"a":' + text + "}}");
const it = new XMLHttpRequest();
it.open("GET", "deep.json");
it.responseType = "json";
it.onload = () => {
  document.title = depth(it.response) === 200000 && body.readyState === 1 ? "whole" : "cut";
};
it.send();
"#;

const LARGE: &str = r#"
const it = new XMLHttpRequest();
it.open("GET", "large.json");
it.responseType = "json";
it.onload = () => {
  const { length } = it.response;
  document.title = length === 12000 && it.response.every((text) => text.length === 1000)
    ? "whole" : "cut";
};
it.send();
"#;

const DEEP_FETCH: &str = r#"
const text = "[".repeat(200000) + "]".repeat(200000);
const depth = (value) => { let n = 0; for (; value; value = value[0]) n++; return n; };
let body = "open";
const query = '{"query":"{a}","variables":{"a":' + text + "}}";
fetch("/graphql", { method: "POST", body: query }).then(() => { body = "done"; }, (error) => { body = error; });
fetch("deep.json").then((answer) => answer.json()).then((value) => {
  document.title = depth(value) === 200000 && body === "open" ? "whole" : "cut " + body;
});
"#;

const LARGE_FETCH: &str = r#"
fetch("large.json").then((answer) => answer.json()).then((value) => {
  document.title = value.length === 12000 && value.every((text) => text.length === 1000)
    ? "whole" : "cut";
});
"#;

const COLLECT: &str = r#"
const host = fetch.constructor("return globalThis")();
const known = [];
const make = () => { for (let i = 0; i < 500; i++) {
  const request = new XMLHttpRequest();
  request.onload = request.upload.onload = () => request;
  request.open("GET", "data.json");
  request.responseType = "json";
  request.addEventListener("loadend", () => { request.response.request = request; });
  request.send();
  HOLD
  known.push(new host.WeakRef(request));
} };
make();
const collect = (turns) => setTimeout(() => {
  host.gc();
  if (turns) return collect(turns - 1);
  document.title = known.filter((request) => request.deref()).length;
}, 1);
collect(6);
"#;

fn run(scratch: &Path, script: &str) -> Result<serde_json::Value, Box<dyn Error>> {
    let site = tempfile::tempdir()?;
    let (html, out) = (site.path().join("index.html"), site.path().join("out.json"));
    let page = format!("<!doctype html><title></title><body><script>{script}</script></body>");
    fs::write(&html, page)?;
    fs::write(site.path().join("data.json"), "{}")?;
    let deep = ["[".repeat(200_000), "]".repeat(200_000)].concat();
    fs::write(site.path().join("deep.json"), deep)?;
    let large = serde_json::to_string(&vec!["é".repeat(1000); 12_000])?;
    fs::write(site.path().join("large.json"), large)?;
    let done = Command::new("node")
        .args(["--expose-gc", "--experimental-vm-modules"])
        .arg(scratch.join("adapters/browserless-execute/worker.mjs"))
        .arg("--document-scripts")
        .arg("--html")
        .arg(&html)
        .arg("--root")
        .arg(site.path())
        .arg("--out")
        .arg(&out)
        .output()?;
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into());
    }
    Ok(serde_json::from_slice(&fs::read(out)?)?)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let path = entry?.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            copy(&path, &to.join(name))?;
        } else {
            fs::copy(&path, to.join(name))?;
        }
    }
    Ok(())
}
