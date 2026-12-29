//! Notices which project files changed, and what kind of change it is.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    time::Duration,
};

pub(super) type SourceScan = BTreeMap<String, (u64, u128)>;

/// How long an emptied file can be one that is still being written. A writer that empties a file
/// first can be held up before it writes, by a busy processor or disk.
const EMPTIED: Duration = Duration::from_secs(1);

// In-place saves can truncate a file before writing it. A build can also
// replace a related set of outputs. Diff against the last published scan
// only after a quiet sample, without starving a continuously busy project.
pub(super) fn settle_changes(
    published: &SourceScan,
    mut current: SourceScan,
    waited: impl Fn() -> Duration,
    mut sample: impl FnMut() -> SourceScan,
) -> SourceScan {
    let mut changes = 0;
    while changes < 3 {
        let next = sample();
        if next != current {
            current = next;
            changes += 1;
            continue;
        }
        // A quiet zero-length sample can still be the gap between truncate and
        // write. Only that transition waits longer. The whole batch shares the
        // time, so an intentional empty save still publishes.
        let is_emptied = current.iter().any(|(path, (len, _))| {
            *len == 0 && published.get(path).is_some_and(|(old, _)| *old > 0)
        });
        if !is_emptied || waited() >= EMPTIED {
            break;
        }
    }
    current
}

pub(super) fn scan_sources(root: &Path) -> SourceScan {
    let mut out = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if matches!(name.as_ref(), ".git" | "node_modules" | "target" | ".dui") {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if dir.ends_with(".next")
                    && matches!(name.as_ref(), "cache" | "dev" | "diagnostics" | "types")
                {
                    continue;
                }
                pending.push(path);
                continue;
            }
            let watched_extension = matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some(
                    "ts" | "tsx"
                        | "js"
                        | "jsx"
                        | "mjs"
                        | "cjs"
                        | "json"
                        | "astro"
                        | "md"
                        | "mdx"
                        | "vue"
                        | "css"
                        | "html"
                        | "htm"
                        | "woff"
                        | "woff2"
                        | "ttf"
                        | "otf"
                        | "png"
                        | "jpg"
                        | "jpeg"
                        | "gif"
                        | "webp"
                        | "avif"
                        | "svg"
                )
            );
            if !kind.is_file() || !(watched_extension || resolution_config(&path)) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |time| time.as_nanos());
            if let Ok(relative) = path.strip_prefix(root)
                && let Some(path) = relative.to_str()
            {
                out.insert(
                    path.replace(std::path::MAIN_SEPARATOR, "/"),
                    (meta.len(), modified),
                );
            }
        }
    }
    out
}

pub(super) fn generated_output(path: &str) -> bool {
    path.split('/')
        .any(|part| matches!(part, ".next" | "build" | "dist" | "out"))
}

/// Whether a build reads the file as code or styles.
pub(super) fn compiled_source(path: &str) -> bool {
    let extension = Path::new(path).extension().and_then(|ext| ext.to_str());
    !generated_output(path)
        && matches!(
            extension,
            Some("ts" | "tsx" | "jsx" | "astro" | "mdx" | "vue" | "css" | "js" | "mjs" | "cjs")
        )
}

pub(super) fn source_edit(
    changed: &[String],
    scan: &BTreeMap<String, (u64, u128)>,
) -> Option<u128> {
    changed
        .iter()
        .filter(|path| compiled_source(path))
        .map(|path| {
            scan.get(path).map(|(_, time)| *time).unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(u128::MAX, |time| time.as_nanos())
            })
        })
        .max()
}

fn resolution_config(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some("tsconfig.json" | "jsconfig.json" | "package.json")
    )
}

pub(super) fn dependency_structure_changed(
    before: &BTreeMap<String, (u64, u128)>,
    after: &BTreeMap<String, (u64, u128)>,
    changed: &[String],
) -> bool {
    changed.iter().any(|path| {
        before.contains_key(path) != after.contains_key(path) || resolution_config(Path::new(path))
    })
}

pub(super) fn scan_changed(
    before: &BTreeMap<String, (u64, u128)>,
    after: &BTreeMap<String, (u64, u128)>,
) -> Vec<String> {
    before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn no_time() -> Duration {
        Duration::ZERO
    }

    #[test]
    fn in_place_save_and_build_burst_use_the_complete_change_set() {
        let before = SourceScan::from([("src/page.tsx".into(), (80, 1))]);
        let truncated = SourceScan::from([("src/page.tsx".into(), (0, 2))]);
        let written = SourceScan::from([("src/page.tsx".into(), (91, 3))]);
        let mut built = written.clone();
        built.insert("dist/client.js".into(), (500, 4));
        let mut samples = [written, built.clone(), built.clone()].into_iter();
        let next = settle_changes(&before, truncated, no_time, || {
            samples.next().expect("bounded rescan")
        });
        assert_eq!(next, built);
        let changed = scan_changed(&before, &next);
        assert_eq!(changed, ["dist/client.js", "src/page.tsx"]);
        assert_eq!(source_edit(&changed, &next), Some(3));
    }

    #[test]
    fn quiet_files_including_intentional_deletions_settle_on_one_rescan() {
        for scan in [
            SourceScan::new(),
            SourceScan::from([("file.tsx".into(), (0, 10))]),
        ] {
            let mut calls = 0;
            assert_eq!(
                settle_changes(&SourceScan::new(), scan.clone(), no_time, || {
                    calls += 1;
                    scan.clone()
                }),
                scan
            );
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn quiet_truncation_waits_for_the_writer_but_publishes_an_empty_save() {
        let file = |len, time| SourceScan::from([("page.tsx".into(), (len, time))]);
        let before = file(80, 1);
        let empty = file(0, 2);
        let written = file(91, 3);
        // Each sample takes 100 ms. The writer goes on after `held` of them.
        let settle = |held: u32| {
            let samples = Cell::new(0);
            let waited = || Duration::from_millis(100) * samples.get();
            let settled = settle_changes(&before, empty.clone(), waited, || {
                samples.set(samples.get() + 1);
                if samples.get() > held {
                    written.clone()
                } else {
                    empty.clone()
                }
            });
            (settled, samples.get())
        };
        assert_eq!(settle(9), (written.clone(), 11));
        assert_eq!(settle(u32::MAX), (empty.clone(), 10));
    }

    #[test]
    fn ordinary_saves_and_deletions_do_not_wait_for_truncation_grace() {
        let before = SourceScan::from([("page.tsx".into(), (80, 1)), ("empty.ts".into(), (0, 1))]);
        let mut written = before.clone();
        written.insert("page.tsx".into(), (91, 2));
        for next in [written, SourceScan::new()] {
            let mut calls = 0;
            assert_eq!(
                settle_changes(&before, next.clone(), no_time, || {
                    calls += 1;
                    next.clone()
                }),
                next
            );
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn continuously_changing_output_cannot_starve_updates() {
        let mut calls = 0;
        let next = settle_changes(&SourceScan::new(), SourceScan::new(), no_time, || {
            calls += 1;
            SourceScan::from([("dist/client.js".into(), (10, calls))])
        });
        assert_eq!(calls, 3);
        assert_eq!(next["dist/client.js"], (10, 3));
    }

    #[test]
    fn scan_changed_reports_each_changed_path_once() {
        let before = BTreeMap::from([("src/a.tsx".to_owned(), (10, 20))]);
        let after = BTreeMap::from([("src/a.tsx".to_owned(), (10, 21))]);
        assert_eq!(scan_changed(&before, &after), vec!["src/a.tsx"]);
    }

    #[test]
    fn nested_config_edit_refreshes_import_topology() {
        let temp = tempfile::tempdir().expect("project");
        let folder = temp.path().join("apps").join("office");
        std::fs::create_dir_all(&folder).expect("subproject");
        let path = folder.join("tsconfig.json");
        std::fs::write(&path, "{}").expect("original");
        let before = scan_sources(temp.path());
        std::fs::write(&path, "{\"compilerOptions\":{}}").expect("changed");
        let after = scan_sources(temp.path());
        let changed = scan_changed(&before, &after);
        assert_eq!(changed, ["apps/office/tsconfig.json"]);
        assert!(super::dependency_structure_changed(
            &before, &after, &changed
        ));
    }

    #[test]
    fn source_edits_and_output_only_rebuilds_are_distinct() {
        let temp = tempfile::tempdir().expect("dir");
        let root = temp.path();
        for path in [
            "src/Page.tsx",
            "dist/main.js",
            ".next/static/chunks/a.mjs",
            ".next/cache/opaque.js",
            "build/chunk.cjs",
        ] {
            let file = root.join(path);
            fs::create_dir_all(file.parent().expect("parent")).expect("parent");
            fs::write(file, "a").expect("file");
        }
        let before = scan_sources(root);
        assert_eq!(before.len(), 4);
        assert!(!before.contains_key(".next/cache/opaque.js"));
        assert!(source_edit(&["src/Page.tsx".to_owned()], &before).is_some());
        fs::write(root.join("dist/main.js"), "changed").expect("rebuild");
        fs::remove_file(root.join(".next/static/chunks/a.mjs")).expect("remove");
        let after = scan_sources(root);
        let changes = scan_changed(&before, &after);
        assert_eq!(changes.len(), 2);
        assert!(changes.iter().all(|path| generated_output(path)));
        assert_eq!(source_edit(&changes, &after), None);
    }

    #[test]
    fn scan_sources_includes_document_and_font_assets() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        std::fs::create_dir_all(root.join("src/assets")).expect("mkdir");
        std::fs::write(root.join("src/app.tsx"), "export default function App() {}").expect("tsx");
        std::fs::write(root.join("src/assets/font.woff2"), b"wOF2test").expect("font");
        std::fs::write(root.join("index.html"), "<html></html>").expect("html");
        let scan = scan_sources(root);
        assert!(scan.contains_key("src/app.tsx"));
        assert!(scan.contains_key("src/assets/font.woff2"));
        assert!(scan.contains_key("index.html"));
    }
}
