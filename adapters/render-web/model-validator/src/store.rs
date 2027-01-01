//! Where a cell's fixture lives. A cell is stored in one of two forms:
//!
//! - a file of its own: its model in `fixtures/cells/<cell>.json` and its capture spec in
//!   `fixtures/specs/<cell>.json` (the form of the cells that already have those files), or
//! - an entry of a cell set: `fixtures/cell-sets/<group>.<family>.json` holds the model and
//!   spec of every other cell of one property family, such as all `style.border*` cells.
//!
//! A cell set keeps the pull request's file count low and stores the shared scaffolding of
//! many cells in one blob; its entries are written compactly but one element per line, so a
//! change to one cell reads as a change to a few lines of it.
use crate::{Result, adapter_root, read_json};
use serde_json::{Map, Value, json};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

pub fn cell_file_name(cell: &str) -> String {
    format!("{}.json", cell.replace('=', "--").replace(':', "@"))
}

/// The file name of the set a cell belongs to: its group and the first word of its name.
pub fn cell_set_name(cell: &str) -> String {
    let name = cell_file_name(cell);
    let name = name.strip_suffix(".json").unwrap_or(&name);
    let subject = name.split("--").next().unwrap_or(name);
    let Some((group, rest)) = subject.split_once('.') else {
        return format!("{subject}.json");
    };
    let word = rest
        .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .unwrap_or(rest.len());
    let family = if word == 0 { rest } else { &rest[..word] };
    if family.is_empty() {
        format!("{group}.json")
    } else {
        format!("{group}.{family}.json")
    }
}

const WIDTH: usize = 100;

/// JSON with an array or object on one line when it fits in `WIDTH` columns and one element
/// per line otherwise.
pub fn compact_json(value: &Value) -> String {
    fn write(value: &Value, indent: &str, out: &mut String) {
        let flat = value.to_string();
        let (open, close) = match value {
            Value::Array(items) if !items.is_empty() => ('[', ']'),
            Value::Object(items) if !items.is_empty() => ('{', '}'),
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => return out.push_str(&flat),
        };
        if indent.len() + flat.encode_utf16().count() <= WIDTH {
            return out.push_str(&flat);
        }
        let inner = format!("{indent}  ");
        out.push(open);
        let mut mark = "\n";
        let mut start = |out: &mut String| {
            out.push_str(mark);
            out.push_str(&inner);
            mark = ",\n";
        };
        if let Value::Object(items) = value {
            for (key, item) in items {
                start(out);
                out.push_str(&Value::from(key.as_str()).to_string());
                out.push_str(": ");
                write(item, &inner, out);
            }
        } else if let Value::Array(items) = value {
            for item in items {
                start(out);
                write(item, &inner, out);
            }
        }
        out.push('\n');
        out.push_str(indent);
        out.push(close);
    }
    let mut out = String::new();
    write(value, "", &mut out);
    out
}

/// The text of each set file, from an object of what each cell stores. `member` names the
/// entries in the file.
pub fn cell_sets(entries: Map<String, Value>, member: &str) -> Vec<(String, String)> {
    let mut sets: Map<String, Value> = Map::new();
    for (cell, stored) in entries {
        let set = sets.entry(cell_set_name(&cell)).or_insert(json!({}));
        set[cell] = stored;
    }
    sets.into_iter()
        .map(|(file, cells)| {
            let mut set = json!({ "schemaVersion": 1 });
            set[member] = cells;
            (file, format!("{}\n", compact_json(&set)))
        })
        .collect()
}

/// Writes the fixtures of one `generate` run. A cell that already has files of its own keeps
/// them; every other cell goes to its set. `finish` writes the sets and removes every fixture
/// file the run did not write.
pub struct FixtureWriter {
    root: PathBuf,
    own_files: HashSet<String>,
    in_sets: HashSet<String>,
    sets: Map<String, Value>,
}

const DIRS: [&str; 3] = ["cells", "specs", "cell-sets"];

fn json_files(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name.ends_with(".json") {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

impl FixtureWriter {
    pub fn open() -> Result<Self> {
        Self::at(adapter_root().join("fixtures"))
    }

    fn at(root: PathBuf) -> Result<Self> {
        for dir in DIRS {
            fs::create_dir_all(root.join(dir))?;
        }
        let mut in_sets = HashSet::new();
        for file in json_files(&root.join("cell-sets"))? {
            let set = read_json(&root.join("cell-sets").join(&file))?;
            let cells = set["cells"]
                .as_object()
                .filter(|_| set["schemaVersion"] == 1)
                .ok_or_else(|| format!("{file}: unknown cell set schema"))?;
            for cell in cells.keys() {
                if cell_set_name(cell) != file {
                    return Err(format!("{cell}: stored in {file}, not its set").into());
                }
                in_sets.insert(cell.clone());
            }
        }
        Ok(Self {
            root,
            own_files: HashSet::new(),
            in_sets,
            sets: Map::new(),
        })
    }

    /// Every stored model and spec must have exactly one producer, including
    /// entries inside a set whose other cells are still generated.
    #[cfg(test)]
    pub fn check_coverage(self, ids: &[&str]) -> Result<()> {
        let mut sets = self.in_sets;
        let mut own = HashSet::new();
        let mut families = HashSet::new();
        for &id in ids {
            if sets.remove(id) {
                families.insert(cell_set_name(id));
            } else {
                assert!(own.insert(cell_file_name(id)), "duplicate fixture {id}");
            }
        }
        assert!(sets.is_empty(), "unproduced cell set entries: {sets:?}");
        for (dir, expected) in DIRS.into_iter().zip([&own, &own, &families]) {
            let saved: HashSet<_> = json_files(&self.root.join(dir))?.into_iter().collect();
            assert_eq!(&saved, expected, "{dir} must match the generated rows");
        }
        Ok(())
    }

    /// Whether the cell has files of its own. A model without its spec, or the reverse, is an
    /// error.
    fn has_own_files(&self, cell: &str) -> Result<bool> {
        let file = cell_file_name(cell);
        let model = self.root.join("cells").join(&file).exists();
        if model != self.root.join("specs").join(&file).exists() {
            return Err(
                format!("{cell}: fixture model and spec must both exist or neither").into(),
            );
        }
        Ok(model)
    }

    /// Stores one cell and returns the fixture reference its column row names.
    pub fn write(&mut self, cell: &str, model: Value, spec: Value) -> Result<String> {
        if !self.has_own_files(cell)? {
            self.sets
                .insert(cell.to_owned(), json!({ "model": model, "spec": spec }));
            return Ok(format!(
                "adapters/render-web/fixtures/cell-sets/{}#{cell}",
                cell_set_name(cell)
            ));
        }
        if self.in_sets.contains(cell) {
            return Err(format!("{cell}: stored both in its own files and in a cell set").into());
        }
        let file = cell_file_name(cell);
        for (dir, value) in [("cells", model), ("specs", spec)] {
            let text = format!("{}\n", serde_json::to_string_pretty(&value)?);
            fs::write(self.root.join(dir).join(&file), text)?;
        }
        let reference = format!("adapters/render-web/fixtures/cells/{file}");
        self.own_files.insert(file);
        Ok(reference)
    }

    pub fn finish(self) -> Result<()> {
        let mut files = HashSet::new();
        for (file, text) in cell_sets(self.sets, "cells") {
            fs::write(self.root.join("cell-sets").join(&file), text)?;
            files.insert(file);
        }
        for (dir, keep) in DIRS
            .into_iter()
            .zip([&self.own_files, &self.own_files, &files])
        {
            let dir = self.root.join(dir);
            for name in json_files(&dir)? {
                if !keep.contains(&name) {
                    remove(&dir.join(name))?;
                }
            }
        }
        Ok(())
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_holds_the_cells_of_one_property_family() {
        for (cell, file) in [
            ("style.borderTopWidth=length:px", "style.border.json"),
            ("motion.trigger.state", "motion.trigger.json"),
            ("input.text-decoration=none", "input.text.json"),
            ("role.textField", "role.text.json"),
            ("plain", "plain.json"),
        ] {
            assert_eq!(cell_set_name(cell), file);
        }
        assert_eq!(
            cell_file_name("style.top=length:px"),
            "style.top--length@px.json"
        );
    }

    #[test]
    fn a_value_is_split_only_where_it_passes_the_width() {
        let words = vec!["水".repeat(20); 5];
        let value = json!({ "a": words, "b": [], "c": { "d": 1.5 } });
        let line = format!("    \"{}\"", "水".repeat(20));
        let expected = format!(
            "{{\n  \"a\": [\n{}\n  ],\n  \"b\": [],\n  \"c\": {{\"d\":1.5}}\n}}",
            [line.as_str(); 5].join(",\n")
        );
        assert_eq!(compact_json(&value), expected);
        // Exactly 100 columns stay on one line.
        assert!(!compact_json(&json!(["x".repeat(96)])).contains('\n'));
        assert!(compact_json(&json!(["x".repeat(97)])).contains('\n'));
    }
}
