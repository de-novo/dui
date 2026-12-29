//! Experimental document runner. The product adapter owns the only JS host,
//! including the process budget, deterministic inputs and artifact boundary.
use dui_ports::BrowserlessExecutionJob;
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::{error::Error, fs, path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|key| key == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}
pub fn run(args: &[String]) -> Result<()> {
    let opt = |name| option(args, name);
    let html = path::absolute(opt("--html").ok_or("missing --html")?)?;
    let root = match opt("--root") {
        Some(value) => path::absolute(value)?,
        None => html.parent().ok_or("missing document folder")?.to_owned(),
    };
    let out = path::absolute(opt("--out").unwrap_or("browserless-dom.json"))?;
    let dimension = |name, default| {
        opt(name)
            .and_then(|n| n.parse::<u32>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(default)
    };
    let state = match opt("--state-json") {
        Some(file) => serde_json::from_slice(&fs::read(file)?)?,
        None => json!({}),
    };
    let job = BrowserlessExecutionJob {
        artifact_root: root,
        html,
        module: opt("--module").map(str::to_owned),
        base_url: opt("--base-url").unwrap_or("https://dui.local/").to_owned(),
        width: dimension("--width", 1440),
        height: dimension("--height", 920),
        state,
        bootstrap_js: opt("--bootstrap-js").map(path::absolute).transpose()?,
        probe_global: Some("__debugY".into()),
        ..BrowserlessExecutionJob::default()
    };
    let result = BrowserlessRenderer::new().execute_with_inputs(
        &job,
        opt("--fixed-now").map(str::parse).transpose()?,
        opt("--seed").map(str::parse).transpose()?,
    )?;
    if !result.stderr.is_empty() {
        eprint!("{}", result.stderr);
    }
    let report = project(result.output);
    fs::create_dir_all(out.parent().ok_or("missing output directory")?)?;
    let mut bytes = serde_json::to_vec_pretty(&report)?;
    bytes.push(b'\n');
    if bytes.len() as u64 > job.output_size_cap_bytes {
        return Err("diagnostic output exceeds worker report limit".into());
    }
    fs::write(&out, bytes)?;
    let mut summary = json!({"out":out,"settled":report["settled"],"elements":report["metrics"]["elementCount"],
        "wallMs":report["metrics"]["wallMs"],"maxRssBytes":report["metrics"]["maxRssBytes"],
        "pendingNetwork":report["network"]["pending"].as_array().map(Vec::len)});
    if let Some(message) = report["moduleError"].get("message") {
        summary["moduleError"] = message.clone();
    }
    println!("{summary}");
    Ok(())
}
// The diagnostic runner historically reported direct text and a flat list
// below the document element. Never parse serialized HTML to reconstruct it.
fn space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}
fn elements(parent: &Value, depth: usize, out: &mut Vec<Value>) {
    for node in parent["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["kind"] == "element")
    {
        let attributes = &node["attributes"];
        let classes: Vec<_> = attributes["class"]
            .as_str()
            .unwrap_or_default()
            .split(space)
            .filter(|s| !s.is_empty())
            .collect();
        let text: String = node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["kind"] == "text")
            .filter_map(|n| n["value"].as_str())
            .collect();
        let text = text
            .split(space)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let mut row = json!({
            "index":out.len(),"tag":node["tag"],"classes":classes,"attributes":attributes,
            "text":text,"xpath":node["xpath"],"depth":depth
        });
        if let Some(id) = attributes["id"].as_str().filter(|s| !s.is_empty()) {
            row["id"] = id.into();
        }
        out.push(row);
        elements(node, depth + 1, out);
    }
}

// The worker annotates non-JSON values for diagnostics. JSON.stringify
// omitted undefined object members and used null for array slots.
fn debug_value(value: &mut Value) {
    match value {
        Value::Array(values) => {
            for item in values {
                if item["kind"] == "undefined" {
                    *item = Value::Null;
                } else {
                    debug_value(item);
                }
            }
        }
        Value::Object(fields) => fields.retain(|_, v| {
            if v["kind"] == "undefined" {
                return false;
            }
            debug_value(v);
            true
        }),
        _ => {}
    }
}
fn project(mut report: Value) -> Value {
    let mut rows = Vec::new();
    elements(&report["tree"], 0, &mut rows);
    report["metrics"]["elementCount"] = rows.len().into();
    report["elements"] = Value::Array(rows);
    if let Some(mut probe) = report.as_object_mut().and_then(|obj| obj.remove("probe"))
        && probe["kind"] != "undefined"
    {
        debug_value(&mut probe);
        report["debugY"] = probe;
    }
    // A failed module can leave a quiet event queue. Preserve the worker's
    // observation separately from the legacy runner's success flag.
    report["workerSettled"] = report["settled"].clone();
    if !report["moduleError"].is_null() || report["completedWithoutFatalError"] == false {
        report["settled"] = false.into();
    }
    report
}
