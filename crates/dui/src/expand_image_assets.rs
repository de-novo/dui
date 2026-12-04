use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Default)]
pub struct MaterializeOutcome {
    pub copied: usize,
    pub bytes: u64,
    pub linked: usize,
}

struct Materializer {
    project: PathBuf,
    destinations: Vec<PathBuf>,
    by_digest: BTreeMap<String, String>,
    total: u64,
    written: BTreeSet<String>,
}

fn image_extension(path: &str) -> Option<&'static str> {
    Some(
        match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpg",
            "gif" => "gif",
            "webp" => "webp",
            "avif" => "avif",
            "svg" => "svg",
            _ => return None,
        },
    )
}

fn image_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    match extension {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        "avif" => bytes
            .get(4..12)
            .is_some_and(|bytes| bytes.starts_with(b"ftypavif")),
        "svg" => {
            let start = bytes
                .iter()
                .position(|byte| !byte.is_ascii_whitespace())
                .unwrap_or(bytes.len());
            bytes[start..].starts_with(b"<svg") || bytes[start..].starts_with(b"<?xml")
        }
        _ => false,
    }
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return None;
    }
    Some((
        u32::from_be_bytes(bytes[16..20].try_into().ok()?),
        u32::from_be_bytes(bytes[20..24].try_into().ok()?),
    ))
}

fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut offset = 2usize;
    while offset + 9 < bytes.len() {
        if bytes[offset] != 0xff {
            offset += 1;
            continue;
        }
        let marker = bytes[offset + 1];
        offset += 2;
        while marker == 0xff && offset < bytes.len() {
            offset += 1;
        }
        if matches!(marker, 0xd8 | 0x01) || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if offset + 2 > bytes.len() {
            return None;
        }
        let length = u16::from_be_bytes(bytes[offset..offset + 2].try_into().ok()?) as usize;
        if length < 2 || offset + length > bytes.len() {
            return None;
        }
        if matches!(
            marker,
            0xc0 | 0xc1
                | 0xc2
                | 0xc3
                | 0xc5
                | 0xc6
                | 0xc7
                | 0xc9
                | 0xca
                | 0xcb
                | 0xcd
                | 0xce
                | 0xcf
        ) && length >= 7
        {
            return Some((
                u16::from_be_bytes(bytes[offset + 5..offset + 7].try_into().ok()?) as u32,
                u16::from_be_bytes(bytes[offset + 3..offset + 5].try_into().ok()?) as u32,
            ));
        }
        offset += length;
    }
    None
}

fn intrinsic_dimensions(extension: &str, bytes: &[u8]) -> Option<(u32, u32)> {
    match extension {
        "png" => png_dimensions(bytes),
        "jpg" => jpeg_dimensions(bytes),
        _ => None,
    }
}

fn project_image_path(project: &Path, src: &str) -> Option<(PathBuf, &'static str)> {
    let src = src.split('#').next().unwrap_or(src);
    if src.is_empty()
        || src.contains('?')
        || src.contains('%')
        || src.contains('\\')
        || src.chars().any(char::is_control)
        || src.starts_with("//")
    {
        return None;
    }
    let first = src.split('/').next().unwrap_or_default();
    if first.contains(':') {
        return None;
    }
    let absolute = src.starts_with('/');
    let mut relative = src.trim_start_matches('/').to_owned();
    while let Some(rest) = relative.strip_prefix("./") {
        relative = rest.to_owned();
    }
    if relative.is_empty()
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let extension = image_extension(&relative)?;
    let root = project.canonicalize().ok()?;
    let mut candidates = vec![root.join(&relative)];
    if absolute {
        candidates.push(root.join("public").join(&relative));
    }
    for candidate in candidates {
        let Ok(full) = candidate.canonicalize() else {
            continue;
        };
        if full.starts_with(&root) && full.is_file() {
            return Some((full, extension));
        }
    }
    None
}

fn literal_string(expr: &Value) -> Option<&str> {
    (expr.get("kind")?.as_str()? == "literal")
        .then(|| expr.get("value")?.as_str())
        .flatten()
}

fn literal_expr(value: Value) -> Value {
    serde_json::json!({"kind":"literal","value":value})
}

impl Materializer {
    fn materialize(&mut self, src: &str) -> Option<(String, Option<(u32, u32)>)> {
        let (path, extension) = project_image_path(&self.project, src)?;
        let bytes = fs::read(&path).ok()?;
        if bytes.is_empty()
            || bytes.len() as u64 > MAX_IMAGE_BYTES
            || !image_magic_matches(extension, &bytes)
        {
            return None;
        }
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let asset = format!("asset-{digest}.{extension}");
        if !self.by_digest.contains_key(&digest) {
            self.total = self.total.checked_add(bytes.len() as u64)?;
            if self.total > MAX_TOTAL_BYTES {
                return None;
            }
            self.by_digest.insert(digest.clone(), asset.clone());
        }
        if self.written.insert(asset.clone()) {
            for destination in &self.destinations {
                fs::write(destination.join(&asset), &bytes).ok()?;
            }
        }
        Some((asset, intrinsic_dimensions(extension, &bytes)))
    }
}

fn materialize_node(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        if node.get("tag").and_then(Value::as_str) == Some("img")
            && let Some(props) = node.get_mut("props").and_then(Value::as_object_mut)
            && props.get("assetSrc").and_then(literal_string).is_none()
            && let Some(src) = props.get("src").and_then(literal_string).map(str::to_owned)
            && let Some((asset, dimensions)) = materializer.materialize(&src)
        {
            props.insert("assetSrc".into(), literal_expr(Value::String(asset)));
            if let Some((width, height)) = dimensions {
                props
                    .entry("intrinsicWidth")
                    .or_insert_with(|| literal_expr(serde_json::json!(width)));
                props
                    .entry("intrinsicHeight")
                    .or_insert_with(|| literal_expr(serde_json::json!(height)));
            }
            outcome.linked += 1;
        }
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                materialize_node(child, materializer, outcome);
            }
        }
    } else if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            materialize_node(child, materializer, outcome);
        }
    }
}

fn project_root_near_model(model_path: &Path) -> Option<PathBuf> {
    let snapshot = model_path.parent()?.join("snapshot.json");
    let value: Value = serde_json::from_slice(&fs::read(snapshot).ok()?).ok()?;
    let root = value.get("projectRoot")?.as_str()?;
    (!root.is_empty()).then(|| PathBuf::from(root))
}

/// Materialize expansion-proven project-file image bytes next to the run archive and the
/// expanded model. The pure expander stays I/O-free; this composition-root shell performs
/// containment, digest, size and magic validation and writes only content-addressed names.
pub fn materialize_expanded_model(
    model: &mut Value,
    model_path: &Path,
    out_path: Option<&Path>,
) -> MaterializeOutcome {
    let mut outcome = MaterializeOutcome::default();
    let Some(project) = project_root_near_model(model_path) else {
        return outcome;
    };
    let mut destinations = Vec::new();
    if let Some(parent) = model_path.parent() {
        destinations.push(parent.to_path_buf());
    }
    if let Some(parent) = out_path.and_then(Path::parent)
        && !destinations.iter().any(|existing| existing == parent)
    {
        destinations.push(parent.to_path_buf());
    }
    if destinations.is_empty() {
        return outcome;
    }
    let before = destinations
        .iter()
        .flat_map(|dir| {
            fs::read_dir(dir)
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name())
                .collect::<Vec<_>>()
        })
        .collect::<BTreeSet<_>>();
    let mut materializer = Materializer {
        project,
        destinations,
        by_digest: BTreeMap::new(),
        total: 0,
        written: BTreeSet::new(),
    };
    if let Some(components) = model.get_mut("components").and_then(Value::as_array_mut) {
        for component in components {
            if let Some(root) = component.get_mut("root") {
                materialize_node(root, &mut materializer, &mut outcome);
            }
        }
    }
    outcome.copied = materializer
        .written
        .iter()
        .filter(|name| !before.contains(std::ffi::OsStr::new(name.as_str())))
        .count();
    outcome.bytes = materializer.total;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes
    }

    fn model(src: &str) -> Value {
        json!({"components":[{"root":{"kind":"element","tag":"img","props":{"src":{"kind":"literal","value":src}},"children":[]}}]})
    }

    #[test]
    fn materializes_a_contained_png_and_links_content_addressed_bytes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("images")).expect("project");
        fs::write(project.join("images/a.png"), png(17, 11)).expect("png");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        let out = dir.path().join("expanded.json");
        let mut value = model("./images/a.png");
        let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
        assert_eq!(outcome.linked, 1);
        let props = &value["components"][0]["root"]["props"];
        let asset = props["assetSrc"]["value"].as_str().expect("asset");
        assert!(asset.starts_with("asset-"), "{asset}");
        assert!(dir.path().join(asset).is_file());
        assert_eq!(props["intrinsicWidth"]["value"], 17);
        assert_eq!(props["intrinsicHeight"]["value"], 11);
    }

    #[test]
    fn refuses_traversal_remote_and_wrong_magic_sources() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(&project).expect("project");
        fs::write(project.join("fake.png"), b"not an image").expect("fake");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        for src in [
            "../outside.png",
            "https://example.invalid/a.png",
            "fake.png",
        ] {
            let mut value = model(src);
            let outcome = materialize_expanded_model(&mut value, &model_path, None);
            assert_eq!(outcome.linked, 0, "{src}");
            assert!(
                value["components"][0]["root"]["props"]
                    .get("assetSrc")
                    .is_none()
            );
        }
    }
}
