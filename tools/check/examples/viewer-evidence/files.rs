//! Paths, digests and the text rules shared by every evidence command.
use crate::{
    Result,
    json::{self, Json, obj},
};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Component, Path, PathBuf},
};

pub fn hash(data: impl AsRef<[u8]>) -> String {
    hex(Sha256::digest(data))
}

pub fn hex(digest: impl AsRef<[u8]>) -> String {
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn hash_file(path: &Path) -> Result<String> {
    Ok(hash(fs::read(path)?))
}

pub fn read(path: &Path) -> Result<Json> {
    json::parse(&fs::read(path).map_err(|error| named(path, error))?)
}

/// Keep the error kind, so a missing file stays distinct from an unreadable one.
pub fn named(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// Join and normalize without following links or touching the file system.
pub fn join(base: &Path, path: impl AsRef<Path>) -> PathBuf {
    let mut out = PathBuf::new();
    for part in base.join(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            Component::ParentDir if out.has_root() => {}
            Component::ParentDir
            | Component::Normal(_)
            | Component::RootDir
            | Component::Prefix(_) => out.push(part),
        }
    }
    out
}

pub fn absolute(path: impl AsRef<Path>) -> Result<PathBuf> {
    Ok(join(&env::current_dir()?, path))
}

pub fn parent(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

/// Sorted by name in every directory, so a digest does not depend on the file system.
pub fn list(dir: &Path) -> Result<Vec<(String, fs::FileType)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).map_err(|error| named(dir, error))? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "Expected UTF-8 file names")?;
        found.push((name, entry.file_type()?));
    }
    found.sort_by(|a, b| json::order(&a.0, &b.0));
    Ok(found)
}

fn visit(root: &Path, prefix: &str, digest: &mut Sha256) -> Result {
    for (name, kind) in list(&root.join(prefix))? {
        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if kind.is_dir() {
            visit(root, &relative, digest)?;
        } else if kind.is_file() {
            record(digest, &relative, &fs::read(root.join(&relative))?);
        } else {
            return Err("Build evidence requires regular files".into());
        }
    }
    Ok(())
}

pub fn record(digest: &mut Sha256, name: &str, data: &[u8]) {
    digest.update(Json::Arr(vec![name.into(), data.len().into()]).text());
    digest.update(data);
}

/// The identity of a whole directory, by relative path and content.
pub fn digest(root: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    visit(root, "", &mut digest)?;
    Ok(hex(digest.finalize()))
}

pub fn is_digest(value: &Json) -> bool {
    value.str().is_some_and(is_hash)
}

pub fn is_hash(text: &str) -> bool {
    text.len() == 64 && is_hex(text)
}

pub fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// The white space of ECMAScript, which the page's own scripts trim by.
pub fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

pub fn normalize(text: &str) -> String {
    text.split(is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn selected_inputs(model: &Path, chosen: Option<&Path>) -> Option<PathBuf> {
    let sibling = join(parent(model), "source-inputs.json");
    match chosen {
        Some(path) => Some(path.into()),
        None => sibling.exists().then_some(sibling),
    }
}

/// The release plan can reproduce this identity from the input bundle alone.
/// Never publish host paths, request URLs, slot values or asset names.
pub fn input_evidence(inputs: Option<&Path>) -> Result<(Json, Json)> {
    const ESCAPED: &str = "Input asset must stay inside its archive";
    let Some(inputs) = inputs else {
        return Ok((Json::Null, Json::Null));
    };
    let inputs = &absolute(inputs)?;
    let bytes = fs::read(inputs)?;
    let parameters = json::parse(&bytes)?;
    let mut files = Vec::new();
    for (_, asset) in parameters["assets"].entries() {
        let Some(file) = asset["file"].str().filter(|_| asset["value"].is_undef()) else {
            continue;
        };
        if file.is_empty()
            || Path::new(file).is_absolute()
            || file.contains('\\')
            || file.split('/').any(|part| part == "..")
        {
            return Err(ESCAPED.into());
        }
        if !files.iter().any(|known| known == file) {
            files.push(file.to_owned());
        }
    }
    let root = parent(inputs).canonicalize()?;
    let mut assets = Vec::new();
    for file in json::sorted(files) {
        let target = root.join(&file).canonicalize()?;
        if !target.starts_with(&root) || !target.is_file() {
            return Err(ESCAPED.into());
        }
        let digest = hash_file(&target)?;
        assets.push(Json::Arr(vec![file.into(), digest.into()]));
    }
    let assets = if assets.is_empty() {
        Json::Null
    } else {
        hash(Json::Arr(assets).text()).into()
    };
    Ok((hash(&bytes).into(), assets))
}

/// Counts ordered as their `name,count` text, the order saved reports use.
pub fn counts(groups: &[(String, u64)]) -> Json {
    let mut groups: Vec<_> = groups.iter().collect();
    groups.sort_by(|a, b| json::order(&format!("{},{}", a.0, a.1), &format!("{},{}", b.0, b.1)));
    let mut out = obj! {};
    for (name, count) in groups {
        out.set(name.as_str(), *count);
    }
    out
}

pub fn bump(groups: &mut Vec<(String, u64)>, name: &str) {
    if let Some((_, count)) = groups.iter_mut().find(|(known, _)| known == name) {
        *count += 1;
    } else {
        groups.push((name.into(), 1));
    }
}
