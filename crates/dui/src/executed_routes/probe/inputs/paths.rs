use super::Registration;
use std::path::{Component, Path, PathBuf};

// decodeURIComponent leaves the entire original source in use on any error.
fn decode(text: &str) -> Option<String> {
    let mut bytes = text.bytes();
    let mut result = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        result.push(if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            byte
        });
    }
    String::from_utf8(result).ok()
}

fn has_scheme(text: &str) -> bool {
    text.split_once("://").is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
    })
}

fn file_path(text: &str) -> Option<PathBuf> {
    text.strip_prefix("file://")?;
    let url = url::Url::parse(text).ok()?;
    // Node rejects encoded separators and invalid UTF-8 in file URLs.
    let path = url.path().to_ascii_lowercase();
    if path.contains("%2f") || (cfg!(windows) && path.contains("%5c")) {
        return None;
    }
    decode(url.path())?;
    url.to_file_path().ok()
}

pub(super) fn script_path(text: &str) -> Option<&str> {
    let text = text.strip_prefix("./").unwrap_or(text);
    // The probe tests the extension before removing a fragment. Only the
    // final line can contain a query matched by JavaScript's non-dotAll .*.
    let tail = text.rsplit(['\n', '\r', '\u{2028}', '\u{2029}']).next()?;
    let script = |s: &str| {
        [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"]
            .iter()
            .any(|suffix| s.ends_with(suffix))
    };
    if !script(tail) && !tail.match_indices('?').any(|(i, _)| script(&tail[..i])) {
        return None;
    }
    // Only a marker on the final line starts a removable suffix.
    let start = text.len() - tail.len();
    Some(tail.find(['?', '#']).map_or(text, |i| &text[..start + i]))
}

fn resolve(map: &Path, text: &str) -> Option<PathBuf> {
    let drive =
        matches!(text.as_bytes(), [letter, b':', b'/' | b'\\', ..] if letter.is_ascii_alphabetic());
    let path = if drive || text.starts_with(r"\\") {
        PathBuf::from(text)
    } else {
        map.parent()?.join(text)
    };
    // Node resolves dot segments before following symbolic links.
    let mut normalized = PathBuf::new();
    for component in std::path::absolute(path).ok()?.components() {
        match component {
            Component::ParentDir => {
                normalized.pop();
            }
            Component::CurDir => (),
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component)
            }
        }
    }
    normalized.canonicalize().ok()
}

#[cfg(windows)]
fn host_path(path: PathBuf) -> PathBuf {
    use std::path::Prefix;
    match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::VerbatimDisk(_) => PathBuf::from(&path.as_os_str().to_string_lossy()[4..]),
            Prefix::VerbatimUNC(_, _) => {
                PathBuf::from(format!(r"\\{}", &path.as_os_str().to_string_lossy()[8..]))
            }
            Prefix::Verbatim(_) | Prefix::DeviceNS(_) | Prefix::UNC(_, _) | Prefix::Disk(_) => path,
        },
        _ => path,
    }
}

pub(super) fn registration(root: &Path, map: &Path, source: &str) -> Option<Registration> {
    if source.is_empty() || source.starts_with('\0') {
        return None;
    }
    let decoded = decode(source);
    let text = decoded.as_deref().unwrap_or(source);
    let url_path;
    let text = if has_scheme(text) {
        url_path = file_path(text)?;
        url_path.to_str()?
    } else {
        text
    };
    let absolute = resolve(map, script_path(text)?)?;
    // A directory specifier such as chart.js can resolve to a package entry.
    // Leave that decision to the project's actual build tool.
    if absolute
        .components()
        .any(|part| part.as_os_str() == "node_modules")
    {
        return None;
    }
    let relative = absolute
        .strip_prefix(root)
        .ok()?
        .to_str()?
        .replace('\\', "/");
    if relative.is_empty() || relative.starts_with("../") {
        return None;
    }
    #[cfg(windows)]
    let absolute = host_path(absolute);
    Some(Registration { absolute, relative })
}
