//! Offline audits of compare-platform-pictures --proofs output.
mod corners;
mod picture;
mod stripes;
#[cfg(test)]
mod tests;
mod text;

use crate::image::Image;
use serde_json::{Value, json};
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use super::Result;
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if !ok {
        return Err(message.into().into());
    }
    Ok(())
}

pub(super) fn run(mode: &OsStr, runs: &Path, host: &OsStr, options: &[OsString]) -> ExitCode {
    let result = match (mode.to_str(), host.to_str()) {
        (Some("stripes"), Some(name)) if options.is_empty() => stripes::check(runs, name),
        (Some("corners"), _) if options.is_empty() => {
            corners::check(runs, Path::new(host)).map(|()| false)
        }
        (Some("text"), Some(name)) => text::check(runs, name, options),
        _ => Err("expected gpui-pictures stripes|corners|text RUNS HOST".into()),
    };
    match result {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(2),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: impl AsRef<Path>) -> Result<Value> {
    let path = path.as_ref();
    let load = || -> Result<Value> { Ok(serde_json::from_slice(&fs::read(path)?)?) };
    load().map_err(|e| format!("{}: {e}", path.display()).into())
}

fn array(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "expected an array".into())
}

fn number(value: &Value) -> Result<f64> {
    value.as_f64().ok_or_else(|| "expected a number".into())
}

fn string(value: &Value) -> Result<&str> {
    value.as_str().ok_or_else(|| "expected a string".into())
}

fn row<'a>(rows: &'a Value, id: &str) -> Result<&'a Value> {
    let r = array(rows)?
        .iter()
        .find(|r| r["id"] == id)
        .ok_or_else(|| format!("missing {id}"))?;
    require(
        r["unrenderable"] == json!([]) && number(&r["skipped"])? == 0.,
        format!("{id}: incomplete rendering"),
    )?;
    Ok(r)
}

// The host serializes JavaScript numbers, so 1 and 1.0 denote the same fact.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same(v, w))
        }
        _ => a == b,
    }
}

fn measured(source: &Path, host: &str) -> Result<Value> {
    let fixture = read(Path::new(ROOT).join(format!("rules/controls/measured/{host}.v1.json")))?;
    let mut actual = read(source.join("measured.v1.json"))?;
    require(actual.is_object(), "expected measured object")?;
    actual["source"] = fixture["source"].clone();
    require(
        same(&actual, &fixture),
        format!("{host}: measured fixture changed"),
    )?;
    Ok(actual)
}

fn resolved(node: &Value) -> Result<()> {
    require(
        node["unresolvedStyle"].is_null() || node["unresolvedStyle"] == json!([]),
        "unresolved style",
    )
}

fn visit(node: &Value, f: &mut impl FnMut(&Value)) {
    f(node);
    if let Some(children) = node["children"].as_array() {
        for child in children {
            visit(child, f)
        }
    }
}

// Only keyword cells are removed by these audits. All quoted mask
// characters share the single text cell in the render inventory.
fn matches_cell(item: &Value, cell: &str) -> bool {
    let Some(property) = item["property"].as_str() else {
        return false;
    };
    let Some(value) = item["value"]["value"].as_str() else {
        return false;
    };
    item["value"]["kind"] == "keyword"
        && (cell == format!("style.{property}={value}")
            || (cell == "style.textMask=text" && property == "textMask" && value.starts_with('"')))
}

fn remove(node: &mut Value, cell: &str) {
    if let Some(style) = node.get_mut("style").and_then(Value::as_array_mut) {
        style.retain(|d| !matches_cell(d, cell))
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            remove(child, cell)
        }
    }
}

fn without(model: &Value, cell: &str) -> Result<Value> {
    let mut expected = model.clone();
    for component in expected["components"]
        .as_array_mut()
        .ok_or("missing components")?
    {
        remove(&mut component["root"], cell)
    }
    require(expected != *model, format!("no declaration for {cell}"))?;
    Ok(expected)
}

fn redraw(dir: &Path, expected: &Value) -> Result<PathBuf> {
    let mut paths = fs::read_dir(dir.join("without"))?
        .map(|p| p.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    for path in paths {
        if path.extension() == Some(OsStr::new("json"))
            && path
                .file_stem()
                .and_then(OsStr::to_str)
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
            && same(&read(&path)?, expected)
        {
            return Ok(path.with_extension("png"));
        }
    }
    Err(format!("{}: missing exact redraw", dir.display()).into())
}

struct Scene<'a> {
    source: &'a Path,
    dir: &'a Path,
    theme: &'a str,
    scale: usize,
}

impl Scene<'_> {
    fn native(&self, id: &str) -> PathBuf {
        self.source
            .join(format!("pictures/{id}-{}@{}x.png", self.theme, self.scale))
    }

    fn drawn(&self, id: &str) -> PathBuf {
        self.dir.join(format!("dui/{id}-{}.png", self.theme))
    }

    fn model(&self, id: &str) -> Result<Value> {
        read(self.dir.join(format!("expanded/{id}-{}.json", self.theme)))
    }
}
