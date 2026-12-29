//! Source links refer to the selected component in the input model.
//! Never use a path, line number or URL supplied by the replay graph.
use super::Revision;
use dui_core::{
    source_model::{Location, SourceFile, SourceModel},
    state_machine::viewer::SourceProof,
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path},
};

const SOURCE_LIMIT: u64 = 16 * 1024 * 1024;

fn range_matches(text: &str, range: &Location) -> bool {
    let start = range.start as usize;
    let end = range.end as usize;
    let Some(prefix) = text.get(..start) else {
        return false;
    };
    start < end
        && text.get(start..end).is_some()
        && range.line as usize == prefix.bytes().filter(|c| *c == b'\n').count() + 1
        && range.column as usize
            == prefix
                .rsplit('\n')
                .next()
                .unwrap_or_default()
                .chars()
                .count()
                + 1
}

pub(super) fn check(model: &SourceModel, component: &str, revision: &mut Revision) -> SourceProof {
    let mut declarations = model.components.iter().filter(|item| item.id == component);
    let Some(item) = declarations.next() else {
        return SourceProof::Missing;
    };
    if declarations.next().is_some() {
        return SourceProof::Unsupported;
    }
    let loc = &item.location;
    let mut files = model.files.iter().filter(|file| file.path == loc.file);
    let Some(file) = files.next() else {
        return SourceProof::Missing;
    };
    if files.next().is_some() {
        return SourceProof::Unsupported;
    }
    check_file(file, loc, revision)
}

/// This optional line is for a local viewer only. Recheck the bytes at the
/// moment of reading and let the revision check them again before publishing.
pub(super) fn excerpt(location: &Location, sha256: &str, revision: &Revision) -> Option<String> {
    let path = revision
        .app_root()?
        .canonicalize()
        .ok()?
        .join(&location.file);
    if path.canonicalize().ok()? != path {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(SOURCE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if format!("{:x}", Sha256::digest(&bytes)) != sha256 {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    let line = text.lines().nth((location.line as usize).checked_sub(1)?)?;
    let column = (location.column as usize).checked_sub(1)?;
    let start = column.saturating_sub(64);
    let visible = line.chars().skip(start).take(240).collect::<String>();
    Some(format!(
        "{}{}{}",
        if start == 0 { "" } else { "…" },
        visible,
        if line.chars().nth(start + 240).is_some() {
            "…"
        } else {
            ""
        }
    ))
}

fn check_file(file: &SourceFile, loc: &Location, revision: &mut Revision) -> SourceProof {
    let relative = Path::new(&file.path);
    if file.path.contains(['\\', ':'])
        || file.path.chars().any(char::is_control)
        || relative
            .components()
            .any(|p| !matches!(p, Component::Normal(_)))
    {
        return SourceProof::Unsupported;
    }
    let Some(app) = revision.app_root() else {
        return SourceProof::Missing;
    };
    let Ok(root) = app.canonicalize() else {
        return SourceProof::Missing;
    };
    let requested = root.join(relative);
    let Ok(path) = requested.canonicalize() else {
        return SourceProof::Missing;
    };
    if path != requested || !path.starts_with(&root) || !path.is_file() {
        return SourceProof::Unsupported;
    }
    let Some(name) = path.to_str() else {
        return SourceProof::Unsupported;
    };
    let mut bytes = Vec::new();
    let Ok(source) = File::open(&path) else {
        return SourceProof::Missing;
    };
    if source
        .take(SOURCE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return SourceProof::Missing;
    }
    if bytes.len() as u64 > SOURCE_LIMIT {
        return SourceProof::Unsupported;
    }
    if format!("{:x}", Sha256::digest(&bytes)) != file.sha256 {
        return SourceProof::Stale;
    }
    if !std::str::from_utf8(&bytes).is_ok_and(|text| range_matches(text, loc)) {
        return SourceProof::Unsupported;
    }
    if revision.pin_source(name, &file.sha256).is_err() {
        return SourceProof::Stale;
    }
    SourceProof::Verified {
        location: loc.clone(),
        sha256: file.sha256.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_based_scalars_and_zero_based_byte_boundaries() {
        let text = "x\n한글 input";
        let mut loc = Location {
            file: "client.ts".into(),
            line: 2,
            column: 4,
            start: 9,
            end: 14,
        };
        assert!(range_matches(text, &loc));
        loc.column = 7;
        assert!(!range_matches(text, &loc));
        loc.column = 2;
        loc.start = 4;
        assert!(!range_matches(text, &loc));
    }

    #[test]
    fn source_links_require_the_recorded_application_and_revision() {
        use dui_core::source_model::Language;
        use serde_json::json;
        use std::fs;

        let dir = tempfile::tempdir().expect("archive");
        let root = dir.path().canonicalize().expect("project");
        let model = root.join("source-model.json");
        let snapshot = root.join("snapshot.json");
        let app = root.join("apps/catalog");
        fs::create_dir_all(&app).expect("application");
        fs::write(&model, "{}").expect("model");
        let sha = format!("{:x}", Sha256::digest(b"{}"));
        let create = |metadata: serde_json::Value| {
            fs::write(&snapshot, metadata.to_string()).expect("snapshot");
            Revision::new(&model, &sha)
        };
        let file = SourceFile {
            path: "index.html".into(),
            language: Language::Html,
            sha256: format!("{:x}", Sha256::digest(b"<button>")),
            imports: vec![],
        };
        let location = Location {
            file: file.path.clone(),
            line: 1,
            column: 1,
            start: 0,
            end: 8,
        };
        let link = |revision: &mut Revision| check_file(&file, &location, revision);
        // An identically named file outside the selected app is never a substitute.
        fs::write(root.join(&file.path), "<button>").expect("other app");
        let current =
            || create(json!({"projectRoot":root,"app":"apps/catalog"})).expect("revision");
        assert_eq!(link(&mut current()), SourceProof::Missing);
        fs::write(app.join(&file.path), "<button>").expect("source");
        let mut verified = current();
        assert!(matches!(link(&mut verified), SourceProof::Verified { .. }));
        fs::write(app.join(&file.path), "<a>").expect("save");
        assert!(verified.verify().is_err());
        assert_eq!(link(&mut current()), SourceProof::Stale);
        let mut wrong = create(json!({"projectRoot":root,"app":"../catalog"})).expect("revision");
        assert_eq!(link(&mut wrong), SourceProof::Missing);
        assert!(create(json!({"projectRoot":root,"worktree":app})).is_err());
        assert!(create(json!({"projectRoot":root,"worktree":root.join("gone")})).is_err());
    }
}
