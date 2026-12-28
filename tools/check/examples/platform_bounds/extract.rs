//! Own the CLI, model selection, output paths and reports. The existing Node
//! renderer supplies pageHtml and ChromeCdp, including its launch and CDP limits.
use super::{Bounds, Result};
use serde::Serialize;
use serde_json::{Value, value::RawValue};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

const DIST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../adapters/render-web/dist"
);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    page: &'a Path,
    width: f64,
    height: f64,
    scheme: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    render: Option<Render<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Render<'a> {
    model: &'a RawValue,
    input: Input<'a>,
    browser_js: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Input<'a> {
    component: &'a str,
    slots: serde_json::Map<String, Value>,
    #[serde(skip_serializing_if = "str::is_empty")]
    color_scheme: &'a str,
    unresolved_labels: bool,
}

#[derive(Serialize)]
struct Summary<'a> {
    output: &'a Path,
    count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    renderer: Option<&'static str>,
}

fn measure(request: Request<'_>, out: &Path) -> Result<ExitCode> {
    let host = Path::new(DIST).join("extract-web-bounds.js");
    if !host.is_file() {
        return Err(
            "build the reference host with npm --prefix adapters/render-web run build".into(),
        );
    }
    let mut child = Command::new("node")
        .arg(host)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let input = serde_json::to_vec(&request)?;
    let sent = child
        .stdin
        .take()
        .ok_or("missing renderer stdin")?
        .write_all(&input);
    let result = child.wait_with_output()?;
    if !result.status.success() {
        return Err(format!("reference host exited with {}", result.status).into());
    }
    sent?;
    let boxes: Vec<Bounds> = serde_json::from_slice(&result.stdout)?;
    let mut bytes = serde_json::to_vec_pretty(&boxes)?;
    bytes.push(b'\n');
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out, bytes)?;
    let summary = Summary {
        output: out,
        count: boxes.len(),
        renderer: request.render.is_some().then_some("web"),
    };
    println!("{}", serde_json::to_string(&summary)?);
    Ok(ExitCode::SUCCESS)
}

pub(super) fn html(args: &[OsString]) -> Result<ExitCode> {
    let option = |key: &str| {
        args.windows(2)
            .find(|pair| pair[0] == key)
            .map(|pair| &pair[1])
    };
    let page = option("--html")
        .filter(|s| !s.is_empty())
        .ok_or("expected --html PAGE.html")?;
    let width = option("--width").map_or(Ok(390.), |s| s.to_string_lossy().parse())?;
    let height = option("--height").map_or(Ok(844.), |s| s.to_string_lossy().parse())?;
    let scheme = if option("--color-scheme").is_some_and(|s| s == "dark") {
        "dark"
    } else {
        "light"
    };
    let out = option("--out").map_or_else(|| PathBuf::from("web-bounds.json"), PathBuf::from);
    measure(
        Request {
            page: Path::new(page),
            width,
            height,
            scheme,
            render: None,
        },
        &std::path::absolute(out)?,
    )
}

pub(super) fn model(args: &[OsString]) -> Result<ExitCode> {
    let usage = || {
        eprintln!("usage: platform-bounds model MODEL.json WIDTH HEIGHT COLOR_SCHEME OUT.json");
        Ok(ExitCode::from(2))
    };
    let [model, width, height, scheme, out, ..] = args else {
        return usage();
    };
    if [model, width, height, out].iter().any(|s| s.is_empty()) {
        return usage();
    }
    let source = fs::read(model)?;
    let raw: &RawValue = serde_json::from_slice(&source)?;
    let parsed: Value = serde_json::from_slice(&source)?;
    let component = parsed["components"][0]["id"].as_str().unwrap_or("");
    let scheme = scheme.to_string_lossy();
    let render = Render {
        model: raw,
        input: Input {
            component,
            slots: Default::default(),
            color_scheme: &scheme,
            unresolved_labels: true,
        },
        browser_js: fs::read_to_string(Path::new(DIST).join("browser.js"))?,
    };
    let mut page = out.clone();
    page.push(".html");
    let out = Path::new(out);
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    measure(
        Request {
            page: Path::new(&page),
            width: width.to_string_lossy().parse()?,
            height: height.to_string_lossy().parse()?,
            scheme: &scheme,
            render: Some(render),
        },
        out,
    )
}
