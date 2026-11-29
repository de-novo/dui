#!/usr/bin/env python3
"""Cache and replay per-file import-scan diagnostics on a scratch copy of dui 0234313.

The patch touches only crates/dui-lang-typescript/src/syntax.rs. Resolution still
accepts ts, tsx, and css. The watcher still decides when resolution inputs changed.
"""

from pathlib import Path
import hashlib
import sys

PIN_SHA256 = "00b4382f49549114afa5db9865de46d8a57e2d9ae42779762e547089bca714e8"
ASSET_FILTER = 'Some("tsx" | "ts" | "css")'

STRUCT_OLD = """struct CachedFile {
    sha256: String,
    len: u64,
    modified: Option<std::time::SystemTime>,
    file: Arc<File>,
}
"""

STRUCT_NEW = """struct CachedFile {
    sha256: String,
    len: u64,
    modified: Option<std::time::SystemTime>,
    file: Arc<File>,
    /// Import-scan diagnostics for this file's bytes and the resolution inputs of that scan.
    /// Replayed only when the parse is reused and those inputs are unchanged.
    import_diagnostics: Vec<Diagnostic>,
}
"""

READ_OLD = """        let modified = metadata.modified().ok();
        let metadata_hit = cache
"""

READ_NEW = """        let modified = metadata.modified().ok();
        let cached_import_diagnostics = cache
            .as_ref()
            .and_then(|cache| cache.files.get(&path))
            .map(|cached| cached.import_diagnostics.clone())
            .unwrap_or_default();
        let metadata_hit = cache
"""

CONTENT_OLD = """                        CachedFile {
                            sha256,
                            len,
                            modified,
                            file: file.clone(),
                        },
"""

CONTENT_NEW = """                        CachedFile {
                            sha256,
                            len,
                            modified,
                            file: file.clone(),
                            import_diagnostics: Vec::new(),
                        },
"""

PARSE_OLD = """                        CachedFile {
                            sha256,
                            len,
                            modified,
                            file: Arc::new(parsed.clone()),
                        },
"""

PARSE_NEW = """                        CachedFile {
                            sha256,
                            len,
                            modified,
                            file: Arc::new(parsed.clone()),
                            import_diagnostics: Vec::new(),
                        },
"""

SCAN_OLD = """        if refresh_imports || !reused_parse {
            let mut scan = scan_imports(&root, &file, &aliases);
            if file.imports != scan.imports
                || file.ordered_imports != scan.ordered_imports
                || file.bindings != scan.bindings
                || file.dynamic_imports != scan.dynamic_imports
            {
                let mut updated = (*file).clone();
                updated.imports = scan.imports;
                updated.ordered_imports = scan.ordered_imports;
                updated.bindings = scan.bindings;
                updated.dynamic_imports = scan.dynamic_imports;
                file = Arc::new(updated);
            }
            diagnostics.append(&mut scan.diagnostics);
        }
        if let Some(cache) = cache.as_mut() {
            cache.files.insert(
                path.clone(),
                CachedFile {
                    sha256: file.sha256.clone(),
                    len,
                    modified,
                    file: file.clone(),
                },
            );
        }
"""

SCAN_NEW = """        let import_diagnostics = if refresh_imports || !reused_parse {
            let mut scan = scan_imports(&root, &file, &aliases);
            if file.imports != scan.imports
                || file.ordered_imports != scan.ordered_imports
                || file.bindings != scan.bindings
                || file.dynamic_imports != scan.dynamic_imports
            {
                let mut updated = (*file).clone();
                updated.imports = scan.imports;
                updated.ordered_imports = scan.ordered_imports;
                updated.bindings = scan.bindings;
                updated.dynamic_imports = scan.dynamic_imports;
                file = Arc::new(updated);
            }
            let found = std::mem::take(&mut scan.diagnostics);
            diagnostics.extend(found.iter().cloned());
            found
        } else {
            diagnostics.extend(cached_import_diagnostics.iter().cloned());
            cached_import_diagnostics
        };
        if let Some(cache) = cache.as_mut() {
            cache.files.insert(
                path.clone(),
                CachedFile {
                    sha256: file.sha256.clone(),
                    len,
                    modified,
                    file: file.clone(),
                    import_diagnostics,
                },
            );
        }
"""

REPLACEMENTS = (
    (STRUCT_OLD, STRUCT_NEW),
    (READ_OLD, READ_NEW),
    (CONTENT_OLD, CONTENT_NEW),
    (PARSE_OLD, PARSE_NEW),
    (SCAN_OLD, SCAN_NEW),
)


def sha256(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def apply_text(text: str) -> str:
    if ASSET_FILTER not in text:
        raise SystemExit("asset extension filter is missing; refusing to patch")
    for old, new in REPLACEMENTS:
        count = text.count(old)
        if count != 1:
            raise SystemExit(f"anchor count {count}, expected 1")
        text = text.replace(old, new, 1)
    if text.count(ASSET_FILTER) != 1:
        raise SystemExit("asset extension filter changed")
    replay = "diagnostics.extend(cached_import_diagnostics.iter().cloned());"
    if text.count(replay) != 1:
        raise SystemExit("replay branch missing")
    scan_at = text.find("let import_diagnostics = if refresh_imports || !reused_parse {")
    else_at = text.find("} else {\n            diagnostics.extend(cached_import_diagnostics")
    if scan_at < 0 or else_at < 0 or scan_at > else_at:
        raise SystemExit("replay is not the unchanged-input branch")
    body = text[scan_at:else_at]
    if "cached_import_diagnostics" in body:
        raise SystemExit("fresh scan also replays stored diagnostics")
    if "diagnostics.append" in text:
        raise SystemExit("old append path still present")
    return text


def main() -> None:
    if len(sys.argv) != 3 or sys.argv[1] not in {"--apply", "--check"}:
        raise SystemExit("usage: patch.py --apply|--check syntax.rs")
    path = Path(sys.argv[2])
    text = path.read_text()
    if sys.argv[1] == "--check":
        if sha256(text) != PIN_SHA256:
            raise SystemExit(f"syntax.rs sha256 {sha256(text)} is not the pin")
        apply_text(text)
        print(f"pin {PIN_SHA256} anchors match")
        return
    if sha256(text) != PIN_SHA256:
        raise SystemExit(f"refusing to patch syntax.rs sha256 {sha256(text)}")
    path.write_text(apply_text(text))
    print(f"patched {path} was {PIN_SHA256}")


if __name__ == "__main__":
    main()
