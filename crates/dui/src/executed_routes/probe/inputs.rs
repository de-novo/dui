//! Discover project modules from the first probe build. The host sorts the result
//! with localeCompare, preserving insertion order for collation ties.
mod paths;
#[cfg(test)]
mod tests;

use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use std::{
    collections::HashMap,
    fmt, fs,
    io::Read,
    path::{Path, PathBuf},
};

const MAP_BYTES: u64 = 32 << 20;
const TOTAL_BYTES: u64 = 128 << 20;
const OUTPUT_BYTES: usize = 8 << 20;
const ENTRY_LIMIT: usize = 100_000;
const SOURCE_LIMIT: usize = 100_000;

#[derive(Debug, Deserialize, serde::Serialize, PartialEq, Eq)]
pub(super) struct Registration {
    pub(super) absolute: PathBuf,
    pub(super) relative: String,
}

pub(super) fn registrations(
    source_root: &Path,
    artifact: &Path,
) -> Result<Vec<Registration>, String> {
    let Ok(root) = source_root.canonicalize() else {
        return Ok(Vec::new());
    };
    let mut scan = Scan::default();
    scan.directory(&root, artifact, 0)?;
    Ok(scan.files)
}

#[derive(Default)]
struct Scan {
    entries: usize,
    bytes: u64,
    sources: usize,
    output: usize,
    positions: HashMap<String, usize>,
    files: Vec<Registration>,
}

impl Scan {
    fn directory(&mut self, root: &Path, dir: &Path, depth: usize) -> Result<(), String> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(());
        };
        let mut children = Vec::new();
        for entry in entries.flatten() {
            self.entries += 1;
            if self.entries > ENTRY_LIMIT {
                return Err("probe artifact entry limit exceeded".into());
            }
            children.push(entry.file_name());
        }
        children.sort_unstable();
        for name in children {
            let path = dir.join(&name);
            let Ok(meta) = path.symlink_metadata() else {
                continue;
            };
            if meta.is_dir() && depth < 4 {
                self.directory(root, &path, depth + 1)?;
            } else if meta.is_file() && name.to_string_lossy().ends_with(".js.map") {
                self.map(root, &path)?;
            }
        }
        Ok(())
    }

    fn map(&mut self, root: &Path, path: &Path) -> Result<(), String> {
        let Ok(file) = fs::File::open(path) else {
            return Ok(());
        };
        let limit = MAP_BYTES.min(TOTAL_BYTES - self.bytes);
        let mut bytes = Vec::new();
        let read = file.take(limit + 1).read_to_end(&mut bytes);
        self.bytes += bytes.len() as u64;
        if bytes.len() as u64 > limit {
            return Err("probe source map byte limit exceeded".into());
        }
        if read.is_err() {
            return Ok(());
        }
        let Some(sources) = sources(&bytes) else {
            return Ok(());
        };
        self.sources += sources.len();
        if self.sources > SOURCE_LIMIT {
            return Err("probe source count limit exceeded".into());
        }
        for source in sources.into_iter().flatten() {
            if let Some(file) = paths::registration(root, path, &source) {
                self.insert(file)?;
            }
        }
        Ok(())
    }

    fn insert(&mut self, file: Registration) -> Result<(), String> {
        let size = |record: &Registration| {
            serde_json::to_vec(record)
                .map(|bytes| bytes.len() + 1)
                .map_err(|error| error.to_string())
        };
        self.output += size(&file)?;
        if let Some(&index) = self.positions.get(&file.relative) {
            self.output -= size(&self.files[index])?;
            self.files[index] = file;
        } else {
            self.positions
                .insert(file.relative.clone(), self.files.len());
            self.files.push(file);
        }
        if self.output + 1 > OUTPUT_BYTES {
            return Err("probe registration byte limit exceeded".into());
        }
        Ok(())
    }
}

// JSON.parse keeps the final occurrence of a key. Borrow the last sources
// field and skip sourcesContent and extension fields without building a tree.
fn sources(bytes: &[u8]) -> Option<Vec<Option<String>>> {
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let raw = decoder.deserialize_map(LastSources).ok()??;
    decoder.end().ok()?;
    serde_json::Deserializer::from_str(raw.get())
        .deserialize_seq(Sources)
        .ok()
}

#[derive(Deserialize)]
#[serde(field_identifier)]
enum Field {
    #[serde(rename = "sources")]
    Sources,
    #[serde(other)]
    Other,
}

struct LastSources;
impl<'de> Visitor<'de> for LastSources {
    type Value = Option<&'de RawValue>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("source map object")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut last = None;
        while let Some(key) = map.next_key::<Field>()? {
            match key {
                Field::Sources => last = Some(map.next_value()?),
                Field::Other => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(last)
    }
}

struct Sources;
impl<'de> Visitor<'de> for Sources {
    type Value = Vec<Option<String>>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("source array")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        while let Some(raw) = seq.next_element::<&'de RawValue>()? {
            values.push(serde_json::from_str::<String>(raw.get()).ok());
            if values.len() > SOURCE_LIMIT {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                break;
            }
        }
        Ok(values)
    }
}
