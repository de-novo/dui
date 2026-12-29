//! Preserve the declaration, its identity and its input file even when a
//! spelling is shared by several owners or several versions of a specification.
use super::{Map, Set};
use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;

pub const PINS: &str = include_str!("../../../../scripts/platforms/reference/pins.json");
pub const MATRIX: &str = "rules/support-matrix.v1.json";
pub const SAMPLES: &str = "fixtures/native-styles/samples.json";
pub const PAIRS: &str = "fixtures/compiled-styles/inputs.jsonl";
pub const GPUI: &str = "rules/render/gpui.json";
pub const WEB: &str = "rules/render/web.json";
pub const PICTURES: &str = "adapters/render-gpui/fixtures/picture-verdicts.json";
pub const HOSTS: &str = "adapters/render-gpui/fixtures/platform-verdicts.json";

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub id: String,
    pub platform: String,
    pub kind: String,
    pub path: String,
    pub identity: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<String>,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub attributes: Value,
}

impl Declaration {
    pub fn fingerprint(&self) -> Result<String> {
        // Same JSON string escaping and separators as catalog.candidate_id.
        let values = [
            &self.platform,
            &self.kind,
            &self.path,
            &self.identity,
            &self.source,
        ]
        .map(serde_json::to_string)
        .into_iter()
        .collect::<serde_json::Result<Vec<_>>>()?;
        let digest = sha256(format!("[{}]", values.join(", ")).as_bytes());
        Ok(format!("api-{}", &digest[..20]))
    }

    pub fn check(&self, current: bool) -> Result {
        if self.id != self.fingerprint()?
            || self.platform.is_empty()
            || self.kind.is_empty()
            || self.source.is_empty()
            || self.path.is_empty()
            || (current
                && (self.identity.is_empty()
                    || !self.attributes.is_object()
                    || self.binding.is_some()))
            || current == self.mapping.is_some()
        {
            return Err(format!("Invalid declaration: {} ({})", self.path, self.id).into());
        }
        Ok(())
    }

    pub fn destinations(&self) -> impl Iterator<Item = &str> {
        let mapping = self.mapping.as_deref().unwrap_or("");
        let properties = match mapping {
            "unchecked" | "unmapped" | "converter-inert" | "converter-bundle"
            | "converter-value" => "",
            gap if gap.starts_with("unconverted:") => "",
            names if self.platform == "Web" => names,
            value => value.strip_prefix("converter:").unwrap_or(""),
        };
        properties.split(',').filter(|s| !s.is_empty())
    }
}

#[derive(Deserialize)]
struct Group {
    platform: String,
    version: String,
    reader: String,
    files: Vec<Pin>,
}

#[derive(Deserialize)]
struct Pin {
    file: String,
    sha256: String,
}

#[derive(Debug)]
pub struct Edition {
    pub platform: String,
    pub version: String,
    pub reader: String,
}

pub fn editions() -> Result<Map<String, Edition>> {
    let mut result = Map::new();
    for group in serde_json::from_str::<Vec<Group>>(PINS)? {
        for pin in group.files {
            let edition = Edition {
                platform: group.platform.clone(),
                version: group.version.clone(),
                reader: group.reader.clone(),
            };
            if pin.sha256.len() != 64
                || !pin.sha256.bytes().all(|x| x.is_ascii_hexdigit())
                || result.insert(pin.file, edition).is_some()
            {
                return Err("Invalid or repeated SDK pin".into());
            }
        }
    }
    Ok(result)
}

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

const SNAPSHOTS: &str = include_str!("../../../../scripts/platforms/sources.json");

pub const INPUTS: [&str; 10] = [
    "android-tags.jsonl",
    "pins.json",
    "sources.json",
    "candidates.jsonl",
    "references.jsonl",
    "binding-details.json",
    "bindings.csv",
    "catalog.csv",
    "concept-inputs.csv",
    "concepts.csv",
];

pub fn file_hash(file: &Path) -> Result<String> {
    let mut input = File::open(file)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut input, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

pub fn provenance() -> Result<Map<String, String>> {
    [MATRIX, SAMPLES, PAIRS, GPUI, WEB, PICTURES, HOSTS]
        .into_iter()
        .map(|file| Ok((file.to_string(), file_hash(Path::new(file))?)))
        .collect()
}

pub fn verify(root: &Path) -> Result {
    // Only open known files. A report supplied by somebody else is not authority
    // to read arbitrary local paths, even if a checksum happens to match.
    let hashes: Map<String, String> = serde_json::from_slice(&fs::read(root.join("hashes.json"))?)?;
    if hashes.len() != INPUTS.len() {
        return Err("Unexpected inventory inputs".into());
    }
    for name in INPUTS {
        if hashes.get(name) != Some(&file_hash(&root.join(name))?) {
            return Err(format!("Inventory changed: {name}").into());
        }
    }
    if fs::read_to_string(root.join("pins.json"))? != PINS {
        return Err("Different SDK versions or scope. Rebuild the inventory.".into());
    }
    let sources: Value = serde_json::from_slice(&fs::read(root.join("sources.json"))?)?;
    for name in [
        MATRIX,
        "rules/input/native.v1.json",
        "rules/browser-chromium-support.v1.json",
        "crates/dui-css/rules/css-property-values.v1.json",
    ] {
        if sources[name]["sha256"].as_str() != Some(sha256(&fs::read(name)?).as_str()) {
            return Err(format!("Regenerate the catalog using the current {name}").into());
        }
    }
    for (name, url) in serde_json::from_str::<Map<String, String>>(SNAPSHOTS)? {
        if sources[&name]["source"].as_str() != Some(&url)
            || sources[&name]["sha256"]
                .as_str()
                .is_none_or(|s| s.len() != 64)
        {
            return Err(format!("Invalid catalog source {name}").into());
        }
    }
    for folder in ["rules/input/native-inputs", "rules/input/native-values"] {
        for item in fs::read_dir(folder)? {
            let path = item?.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                let name = path.to_string_lossy().replace('\\', "/");
                if sources[&name]["sha256"].as_str() != Some(sha256(&fs::read(&path)?).as_str()) {
                    return Err(format!("Stale input inventory: {name}").into());
                }
            }
        }
    }
    Ok(())
}

pub fn read(root: &Path, current: bool, mut visit: impl FnMut(Declaration) -> Result) -> Result {
    let path = if current {
        "references.jsonl"
    } else {
        "candidates.jsonl"
    };
    let mut ids = Set::new();
    for line in BufReader::new(File::open(root.join(path))?).lines() {
        let d: Declaration = serde_json::from_str(&line?)?;
        d.check(current)?;
        if !ids.insert(d.id.clone()) {
            return Err(format!("Duplicate record in {path}: {}", d.id).into());
        }
        visit(d)?;
    }
    if ids.is_empty() {
        return Err(format!("No declarations in {path}").into());
    }
    Ok(())
}
