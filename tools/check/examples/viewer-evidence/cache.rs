//! Read a deliberately small subset of the v1 remote cache. Hold the exact bytes that
//! were hashed, so parallel jobs cannot observe different cache generations.
use crate::{
    Result,
    files::{self, hash, hex, is_hash, record},
    json::{self, Json, sorted},
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use url::Url;

const MIB: usize = 1024 * 1024;
const SHEETS: usize = 32;
const FONTS: usize = 96;
/// Budgets of the CLI loader for images, icons and script reads that execution fetched
/// into the same cache (`crates/dui/src/remote_resources/intake.rs`).
pub const MAX_RUNTIME_RESOURCES: usize = 96;
pub const MAX_RUNTIME_RESOURCE_BYTES: usize = 8 * MIB;
pub const MAX_TOTAL_RUNTIME_RESOURCE_BYTES: usize = 32 * MIB;

/// A response signature identifies a candidate font. Only the renderer can establish
/// that the font decoded and actually supplied a glyph.
fn font_signature(mime: &str) -> Option<[u8; 4]> {
    match mime {
        "font/woff" => Some(*b"wOFF"),
        "font/woff2" => Some(*b"wOF2"),
        "font/ttf" => Some([0, 1, 0, 0]),
        "font/otf" => Some(*b"OTTO"),
        _ => None,
    }
}

fn direct_font(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| {
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none_or(str::is_empty)
            && url.fragment().is_none_or(str::is_empty)
            && url.as_str() == address
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Sheet,
    Font([u8; 4]),
    Runtime,
}

pub struct Snapshot {
    pub hash: String,
    files: Vec<(String, Vec<u8>)>,
}

struct Reader<'a> {
    root: &'a Path,
    files: HashMap<String, Vec<u8>>,
}

impl Reader<'_> {
    fn read(&mut self, name: &str, limit: usize) -> Option<&[u8]> {
        let path = self.root.join(name);
        let info = path.symlink_metadata().ok()?;
        if !info.is_file() || info.len() > limit as u64 {
            return None;
        }
        let data = fs::read(path).ok()?;
        if data.len() as u64 != info.len() {
            return None;
        }
        Some(self.files.entry(name.into()).insert_entry(data).into_mut())
    }

    /// A link to a folder is not one, also for the cache itself. Joining an empty name
    /// would add a separator, which follows such a link.
    fn directory(&self, path: &Path) -> Option<Vec<String>> {
        let info = path.symlink_metadata().ok()?;
        info.is_dir().then_some(())?;
        let names = files::list(path).ok()?;
        Some(names.into_iter().map(|(name, _)| name).collect())
    }
}

#[derive(Default)]
struct Totals {
    sheets: usize,
    fonts: usize,
    font_bytes: usize,
    runtime: usize,
    runtime_bytes: usize,
}

/// Stylesheets and direct fonts keep their own rules. Every other successful response is
/// a runtime resource bounded by the runtime loader's budgets.
pub fn snapshot(root: &Path) -> Result<Snapshot> {
    read(root).ok_or_else(|| "Expected a bounded, intact stylesheet cache".into())
}

fn read(root: &Path) -> Option<Snapshot> {
    let mut reader = Reader {
        root,
        files: HashMap::new(),
    };
    (reader.directory(root)? == ["blobs", "entries"]).then_some(())?;
    let entries = reader.directory(&root.join("entries"))?;
    let mut blobs = reader.directory(&root.join("blobs"))?;
    if entries.is_empty()
        || entries.len() > SHEETS + FONTS + MAX_RUNTIME_RESOURCES
        || blobs.len() > entries.len()
    {
        return None;
    }
    let mut totals = Totals::default();
    let mut kinds: HashMap<String, String> = HashMap::new();
    for name in entries {
        entry(&mut reader, &name, &mut blobs, &mut kinds, &mut totals)?;
    }
    blobs.is_empty().then_some(())?;
    let mut digest = Sha256::new();
    let mut files = Vec::new();
    for name in sorted(reader.files.keys().cloned()) {
        let data = reader.files.remove(&name)?;
        record(&mut digest, &name, &data);
        files.push((name, data));
    }
    Some(Snapshot {
        hash: hex(digest.finalize()),
        files,
    })
}

fn entry(
    reader: &mut Reader,
    name: &str,
    blobs: &mut Vec<String>,
    kinds: &mut HashMap<String, String>,
    totals: &mut Totals,
) -> Option<()> {
    is_hash(name.strip_suffix(".json")?).then_some(())?;
    let entry = json::parse(reader.read(&format!("entries/{name}"), 65536)?).ok()?;
    let status = entry["status"].count()?;
    let url = entry["url"].str()?;
    let sha256 = entry["sha256"].str()?;
    let content_type = &entry["contentType"];
    if entry["version"].num() != Some(1.0)
        || !(200..300).contains(&status)
        || !(url.starts_with("http://") || url.starts_with("https://"))
        || name != format!("{}.json", hash(format!("remote-resource-v1\n{url}")))
        || !(content_type.is_none() || content_type.str().is_some())
        || !is_hash(sha256)
    {
        return None;
    }
    let mime = content_type.str().unwrap_or_default();
    let mime = files::trim(mime.split(';').next().unwrap_or_default()).to_lowercase();
    let kind = match (font_signature(&mime), mime.as_str()) {
        (Some(signature), _) => Kind::Font(signature),
        (None, "text/css") => Kind::Sheet,
        (None, _) => Kind::Runtime,
    };
    let limit = match kind {
        Kind::Runtime => MAX_RUNTIME_RESOURCE_BYTES,
        Kind::Sheet => MIB,
        Kind::Font(_) => 4 * MIB,
    };
    let (used, budget) = match kind {
        Kind::Runtime => (&mut totals.runtime, MAX_RUNTIME_RESOURCES),
        Kind::Sheet => (&mut totals.sheets, SHEETS),
        Kind::Font(_) => (&mut totals.fonts, FONTS),
    };
    *used += 1;
    if *used > budget || (kind != Kind::Runtime && status != 200) {
        return None;
    }
    if matches!(kind, Kind::Font(_))
        && (!direct_font(url)
            || !entry["finalUrl"].is(url)
            || !entry["accessControlAllowOrigin"].is("*"))
    {
        return None;
    }
    let blob = format!("blobs/{sha256}");
    if !reader.files.contains_key(&blob) {
        let at = blobs.iter().position(|known| known == sha256)?;
        blobs.swap_remove(at);
        (hash(reader.read(&blob, limit)?) == sha256).then_some(())?;
        kinds.insert(blob.clone(), mime.clone());
    }
    let data = &reader.files[&blob];
    if kinds.get(&blob) != Some(&mime) || data.len() > limit {
        return None;
    }
    // The loader budgets each URL, including aliases of a shared blob.
    let sized = entry["bytes"] == Json::from(data.len());
    match kind {
        Kind::Sheet => {}
        Kind::Runtime => {
            totals.runtime_bytes += data.len();
            if !sized || totals.runtime_bytes > MAX_TOTAL_RUNTIME_RESOURCE_BYTES {
                return None;
            }
        }
        Kind::Font(signature) => {
            totals.font_bytes += data.len();
            if !sized
                || data.len() < 12
                || !data.starts_with(&signature)
                || totals.font_bytes > 24 * MIB
            {
                return None;
            }
        }
    }
    Some(())
}

impl Snapshot {
    /// Give one replay its own writable copy of the reviewed bytes.
    pub fn stage(&self, home: &Path) -> Result<PathBuf> {
        let target = home.join("stylesheet-cache");
        fs::create_dir(&target)?;
        for dir in ["entries", "blobs"] {
            fs::create_dir(target.join(dir))?;
        }
        for (name, data) in &self.files {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target.join(name))?
                .write_all(data)?;
        }
        Ok(target)
    }
}
