//! Generated inputs of a load measurement, and proof that a map read all of them.
use crate::{
    Result,
    files::{self, hash_file},
    json::Json,
    proof::require,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
};

/// Capture both contents and replacement metadata. This is an end-point comparison on
/// generated inputs, not a monitor of all filesystem writes.
pub fn snapshot(root: &Path, edited: Option<&Path>) -> Result<String> {
    let mut digest = Sha256::new();
    visit(root, "", edited, &mut digest)?;
    Ok(files::hex(digest.finalize()))
}

fn visit(root: &Path, relative: &str, edited: Option<&Path>, digest: &mut Sha256) -> Result {
    let path = root.join(relative);
    let info = path.symlink_metadata()?;
    let mut record = vec![relative.to_owned(), info.ino().to_string()];
    if Some(path.as_path()) == edited {
        require(info.is_file(), "Expected a regular fixture file")?;
        record.push(info.mode().to_string());
        digest.update(Json::from(record).text());
        return Ok(());
    }
    require(
        info.is_file() || info.is_dir(),
        "Unexpected input file type",
    )?;
    record.extend(stamp_of(&info).map(|value| value.to_string()));
    if info.is_file() {
        record.push(hash_file(&path)?);
    }
    digest.update(Json::from(record).text());
    if info.is_dir() {
        for (name, _) in files::list(&path)? {
            let child = Path::new(relative).join(name);
            visit(root, &child.to_string_lossy(), edited, digest)?;
        }
    }
    Ok(())
}

/// Replacing, touching or rewriting a file changes at least one of these.
fn stamp_of(info: &fs::Metadata) -> [i128; 7] {
    [
        info.ino().into(),
        info.mode().into(),
        info.ctime().into(),
        info.ctime_nsec().into(),
        info.mtime().into(),
        info.mtime_nsec().into(),
        info.size().into(),
    ]
}

pub fn stamp(path: &Path) -> Result<[i128; 7]> {
    Ok(stamp_of(&path.symlink_metadata()?))
}

pub fn write_page(root: &Path, page: usize, run: usize, list: &str) -> Result {
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><title>Records {page} run {run}</title></head><body><main><h1>Screen {page}</h1><ol>{list}</ol></main></body></html>"
    );
    Ok(fs::write(root.join(format!("view-{page}.html")), html)?)
}

pub fn list(items: usize) -> String {
    let mut list = String::new();
    for i in 0..items {
        let _ = write!(list, "<li data-key=\"{i}\">Record {i}</li>");
    }
    list
}

/// Totals alone cannot establish a fresh map. Check the run in the first title and every
/// item in its own document, in order.
pub fn verify(model: &Json, screens: usize, items: usize, run: usize) -> Result {
    let mut components = HashMap::new();
    for component in model["components"].items() {
        let id = component["id"].str().ok_or("Missing component ID")?;
        let fresh = components.insert(id, &component["root"]).is_none();
        require(fresh, "Repeated component")?;
    }
    let mapped = model["screens"].items();
    require(mapped.len() == screens, "Unexpected number of screens")?;
    let routes: HashMap<_, _> = mapped
        .iter()
        .filter_map(|screen| Some((screen["route"].str()?, screen)))
        .collect();
    for i in 0..screens {
        let file = format!("view-{i}.html");
        let screen = routes
            .get(format!("/{file}").as_str())
            .ok_or("Missing screen")?;
        let run = if i == 0 { run } else { 0 };
        require(
            screen["name"].is(&format!("Records {i} run {run}")),
            "Screen from another run",
        )?;
        let component = format!("{file}#document");
        require(
            screen["component"].is(&component),
            "Screen of another document",
        )?;
        let root = components
            .get(component.as_str())
            .ok_or("Missing document")?;
        let mut ids = HashSet::new();
        let mut pending = vec![*root];
        while let Some(node) = pending.pop() {
            if node["kind"].is("element") && node["tag"].is("li") {
                let id = node["id"].str().filter(|id| !id.is_empty());
                let key = &node["props"]["data-key"];
                let expected = ids.len().to_string();
                require(id.is_some_and(|id| ids.insert(id)), "Repeated list element")?;
                require(
                    key["kind"].is("literal") && key["value"].is(&expected),
                    "List element out of order",
                )?;
            }
            pending.extend(node["children"].items().iter().rev());
        }
        require(ids.len() == items, "Unexpected number of list elements")?;
    }
    Ok(())
}
