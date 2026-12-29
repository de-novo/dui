//! The source files of an app, and the files that its relative imports name.
use super::text::{
    EXTENSIONS, compare, extension, has_infix, is_declaration_file, is_test_file,
    without_js_extension,
};
use regex::Regex;
use std::{collections::BTreeSet, fs, io::ErrorKind, path::Path};

const IGNORED: [&str; 11] = [
    "node_modules",
    "dist",
    "build",
    "coverage",
    "android",
    "ios",
    "__tests__",
    "__mocks__",
    "test",
    "tests",
    "e2e",
];

/// An I/O failure in the words of Node, as the limitations of an inventory show it.
fn describe(error: &std::io::Error, call: &str, path: &str) -> String {
    let kind = error.kind();
    let reason = if kind == ErrorKind::NotFound {
        "ENOENT: no such file or directory"
    } else if kind == ErrorKind::PermissionDenied {
        "EACCES: permission denied"
    } else {
        return format!("{error}, {call} '{path}'");
    };
    format!("{reason}, {call} '{path}'")
}

pub(super) fn read(path: &str) -> Result<String, String> {
    fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|error| describe(&error, "open", path))
}

/// Join and normalize without looking at the disk, as `path.resolve` does.
pub(super) fn resolve(base: &str, path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let base = if path.starts_with('/') { "" } else { base };
    for part in base.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

fn inside<'a>(root: &str, file: &'a str) -> Option<&'a str> {
    file.strip_prefix(root.trim_end_matches('/'))?
        .strip_prefix('/')
}

/// The path below `root` with forward slashes.
pub(super) fn relative<'a>(root: &str, file: &'a str) -> &'a str {
    inside(root, file).unwrap_or(file)
}

fn parent(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// The files that an import can mean, in the order in which they are tried.
pub(super) fn candidates(from: &str, specifier: &str) -> impl Iterator<Item = String> {
    let raw = resolve(parent(from), specifier);
    let bare = without_js_extension(&raw).map(str::to_owned);
    std::iter::once(raw).chain(bare).flat_map(|stem| {
        let files = EXTENSIONS.map(|extension| format!("{stem}{extension}"));
        let indexes = EXTENSIONS.map(|extension| format!("{stem}/index{extension}"));
        std::iter::once(stem).chain(files).chain(indexes)
    })
}

/// Every source file under `dir` in name order. An Expo Router app directory gives a route to
/// folders such as `test`, so only its installed packages are left out.
pub(super) fn sources(dir: &str, expo: bool) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    collect(dir, expo, &mut found)?;
    Ok(found)
}

fn collect(dir: &str, expo: bool, found: &mut Vec<String>) -> Result<(), String> {
    let scan = |error: std::io::Error| describe(&error, "scandir", dir);
    let mut entries = fs::read_dir(dir)
        .map_err(scan)?
        .map(|entry| {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            Ok((name, entry.file_type()?))
        })
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(scan)?;
    entries.sort_by(|a, b| compare(&a.0, &b.0));
    for (name, kind) in entries {
        if name.starts_with('.') {
            continue;
        }
        let file = format!("{}/{name}", dir.trim_end_matches('/'));
        let ignored = if expo {
            name == "node_modules"
        } else {
            IGNORED.contains(&name.as_str())
        };
        if kind.is_dir() && !ignored {
            collect(&file, expo, found)?;
        } else if kind.is_file()
            && EXTENSIONS.contains(&extension(&file))
            && !is_declaration_file(&file)
            && !is_test_file(&file)
        {
            found.push(file);
        }
    }
    Ok(())
}

fn imported(root: &str, from: &str, specifier: &str) -> Option<String> {
    candidates(from, specifier).find(|file| {
        inside(root, file).is_some_and(|path| {
            !has_infix(file, &["web"])
                && !is_declaration_file(file)
                && !is_test_file(file)
                && !path
                    .split('/')
                    .any(|part| part.starts_with('.') || IGNORED.contains(&part))
        }) && Path::new(file).is_file()
    })
}

/// The files and everything that they reach through relative imports, in name order.
pub(super) fn reachable(root: &str, initial: &[String]) -> Result<Vec<String>, String> {
    let import = Regex::new(
        r#"(?:from[[\s\x{FEFF}]--\x{85}]+|import[[\s\x{FEFF}]--\x{85}]*\([[\s\x{FEFF}]--\x{85}]*)["'](\.[^"']+)["']"#,
    )
    .map_err(|error| error.to_string())?;
    let mut collected: BTreeSet<String> = initial.iter().cloned().collect();
    let mut queue = initial.to_vec();
    let mut next = 0;
    while let Some(file) = queue.get(next).cloned() {
        next += 1;
        let Ok(text) = read(&file) else { continue };
        for found in import.captures_iter(&text) {
            let Some(target) = imported(root, &file, &found[1]) else {
                continue;
            };
            if collected.insert(target.clone()) {
                queue.push(target);
            }
        }
    }
    let mut files: Vec<String> = collected.into_iter().collect();
    files.sort_by(|a, b| compare(a, b));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_resolve_like_node_paths() {
        assert_eq!(resolve("/a/b", "../c/./d//e/"), "/a/c/d/e");
        assert_eq!(resolve("/a", "../../.."), "/");
        assert_eq!(resolve("/a", "/b"), "/b");
        let found: Vec<String> = candidates("/a/b.ts", "./c.js").collect();
        assert_eq!(found[0], "/a/c.js");
        assert_eq!(found[17], "/a/c");
        assert_eq!(found[18], "/a/c.tsx");
        assert_eq!(found.last().map(String::as_str), Some("/a/c/index.cjs"));
    }
}
