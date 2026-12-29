//! Generate the small Web project used to compare control baselines to inline text.
//! Pass a new directory, then run "dui map ." there. The public build starts with
//! an empty main so the viewer must execute the build to reproduce the rows.
use std::{env, fmt::Write, fs, path::PathBuf};

const HEADER: &str = concat!(
    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">"#,
    r#"<meta name="viewport" content="width=device-width,initial-scale=1">"#,
    r#"<title>Control text rows</title><link rel="stylesheet" href="assets/rows.css">"#,
    r#"<script type="module" src="assets/index.js"></script></head><body><main>"#,
);
const FOOTER: &str = "</main></body></html>";
const INTRO: &str = concat!(
    "<h1>Control text rows</h1><h2>20 px line with a 17 px font box</h2>",
    r#"<div class="row top"><button>Save</button><button>Settings</button>"#,
    r#"<input aria-label="Name" value="First name"></div>"#,
    r#"<h2 class="first">Text, textarea and field</h2>"#,
    "<p>Line height in pixels, shown in each column.</p>",
);
const RULES: &str = concat!(
    "html {font-size:16px;color-scheme:light}* {box-sizing:border-box}",
    "body,main,p,h1,h2 {margin:0}body {background:#fff;color:#142330;font-family:Arial,sans-serif}",
    "main {width:390px;max-width:100%;padding:20px}",
    "h1 {font-size:19px;line-height:24px;height:40px}h2 {font-size:14px;line-height:20px;height:28px}",
    "p {font-size:13px;line-height:18px;color:#354967;height:28px}h2.first {height:28px}",
    ".row {display:flex;align-items:flex-start;height:40px;gap:8px}",
    ".row>* {display:block;appearance:none;font-family:Arial,sans-serif;font-size:15px;",
    "font-weight:400;text-align:left;white-space:pre;padding:0 6px;width:106px;min-width:0;",
    "flex-shrink:0;border:0;margin:0;color:#142330;background:#e8f3fc;resize:none;",
    "border-radius:0;overflow:hidden}.row>span {background:#e7f7ef}.top{height:46px}",
    ".top>*{height:36px;line-height:20px}.last {height:36px}",
);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let (Some(dir), None) = (args.next(), args.next()) else {
        return Err("usage: control-rows NEW_DIRECTORY".into());
    };
    let dir = PathBuf::from(dir);
    let mut rows = String::from(INTRO);
    let mut css = String::from(RULES);
    // Cross both the whole-pixel and 1/64 px rounding boundaries.
    let heights = [
        "19", "18.999", "18.98", "20.999", "21", "22.999", "20.5", "16", "16.98",
    ];
    for (i, h) in heights.iter().enumerate() {
        write!(css, ".h{i}>*{{height:{h}px;line-height:{h}px}}")?;
        write!(rows, r#"<div class="row h{i}"><span>Hg {h}</span>"#)?;
        write!(
            rows,
            r#"<textarea aria-label="Area {h}" rows="1">Hg {h}</textarea>"#
        )?;
        write!(
            rows,
            r#"<input aria-label="Text {h}" value="Hg {h}"></div>"#
        )?;
    }
    rows.push_str("<h2>Text, plain menu and button</h2>");
    for (i, h) in heights.iter().take(5).enumerate() {
        write!(rows, r#"<div class="row h{i}"><span>Hg {h}</span>"#)?;
        write!(
            rows,
            r#"<select aria-label="Options {h}"><option>Hg {h}</option></select>"#
        )?;
        write!(rows, "<button>Hg {h}</button></div>")?;
    }
    fs::create_dir(&dir)?;
    fs::create_dir_all(dir.join("dist/assets"))?;
    let source = HEADER.replace("=\"assets/", "=\"dist/assets/");
    fs::write(dir.join("index.html"), format!("{source}{rows}{FOOTER}"))?;
    fs::write(dir.join("dist/index.html"), format!("{HEADER}{FOOTER}"))?;
    fs::write(dir.join("dist/assets/rows.css"), css)?;
    fs::write(
        dir.join("dist/assets/index.js"),
        format!("document.querySelector('main').innerHTML = '{rows}';"),
    )?;
    Ok(())
}
