//! Every local byte comes from a reviewed file. Only the two declared routes
//! for each plain .any.js test are in scope. Stage just the requested realm.
use super::{Realm, Result, Source, digest, worker::Entry};
use crate::web_api::{Map, Set, evidence};
use serde::Deserialize;
use std::{fs, path::Path};

pub(super) const HARNESS: &str = "resources/testharness.js";
pub(super) const PLAN: &str =
    include_str!("../../../../../../scripts/platforms/reference/web-window-tests.v1.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Expected {
    pub sha256: String,
    pub subtests: usize,
    pub names_sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Plan {
    version: u8,
    commit: String,
    testharness_sha256: String,
    prefix: String,
    tests: Map<String, Expected>,
}

pub(super) struct Page<'a> {
    pub source: &'a Source,
    pub window: String,
    pub worker: String,
    pub expected: Expected,
    pub wrapper: String,
    pub entry: Option<Entry>,
}

impl Page<'_> {
    pub fn route(&self) -> &str {
        if self.entry.is_some() {
            &self.worker
        } else {
            &self.window
        }
    }
}

fn bytes(root: &Path, path: &str, expected: &str) -> Result<Vec<u8>> {
    let data = fs::read(root.join(path))?;
    if digest(&data) != expected {
        return Err(format!("unexpected WPT bytes for {path}").into());
    }
    Ok(data)
}

fn pages(sources: &[Source], plan: Plan, realm: Realm) -> Result<Vec<Page<'_>>> {
    let meta = evidence::from_str(super::super::PIN)?;
    if plan.version != 1
        || meta["commit"] != plan.commit
        || plan.prefix.is_empty()
        || plan.tests.is_empty()
    {
        return Err("missing or mismatched WPT test selection".into());
    }
    let mut selected = plan.tests;
    let mut pages = Vec::new();
    for source in sources
        .iter()
        .filter(|s| s.source.starts_with(&plan.prefix) && s.source.ends_with(".any.js"))
    {
        let path = &source.source;
        let expected = selected
            .remove(path)
            .ok_or_else(|| format!("unreviewed WPT source {path}"))?;
        if source.kind != "testharness"
            || source.specs.is_empty()
            || expected.subtests == 0
            || expected.names_sha256.len() != 64
            || !path.split('/').all(|part| {
                super::super::component(part)
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            })
        {
            return Err(format!("invalid WPT source {path}").into());
        }
        let stem = path.strip_suffix(".js").ok_or("invalid WPT source")?;
        let window = format!("/{stem}.html");
        let worker = format!("/{stem}.worker.html");
        if source.urls.len() != 2
            || !source.urls.contains(&window)
            || !source.urls.contains(&worker)
        {
            return Err(format!("unreviewed WPT realms or variants for {path}").into());
        }
        let (wrapper, entry) = match realm {
            Realm::Window => (
                format!(
                    r#"<!doctype html><meta charset="utf-8"><title>WPT Window</title><body><div id="log"></div><script src="/{HARNESS}"></script><script src="/{path}"></script></body>"#
                ),
                None,
            ),
            Realm::Worker => {
                let (wrapper, entry) = Entry::wrappers(stem, &plan.testharness_sha256)?;
                (wrapper, Some(entry))
            }
        };
        pages.push(Page {
            source,
            window,
            worker,
            expected,
            wrapper,
            entry,
        });
    }
    if !selected.is_empty() {
        return Err("reviewed WPT file missing from the manifest".into());
    }
    Ok(pages)
}

pub(super) fn stage<'a>(
    sources: &'a [Source],
    root: &Path,
    app: &Path,
    realm: Realm,
) -> Result<Vec<Page<'a>>> {
    let plan: Plan = serde_json::from_value(evidence::from_str(PLAN)?)?;
    if !sources
        .iter()
        .any(|s| s.source == HARNESS && s.kind == "support")
    {
        return Err("WPT harness missing from manifest".into());
    }
    let harness = bytes(root, HARNESS, &plan.testharness_sha256)?;
    let pages = pages(sources, plan, realm)?;
    fs::create_dir_all(app.join("resources"))?;
    fs::write(app.join(HARNESS), harness)?;
    let mut links = String::from("<!doctype html><meta charset=\"utf-8\">");
    for page in &pages {
        let src = &page.source.source;
        let script = bytes(root, src, &page.expected.sha256)?;
        let file = app.join(src);
        fs::create_dir_all(file.parent().ok_or("invalid test location")?)?;
        fs::write(file, script)?;
        if let Some(entry) = &page.entry {
            fs::write(app.join(&entry.path), &entry.script)?;
        }
        fs::write(app.join(&page.route()[1..]), &page.wrapper)?;
        links.push_str(&format!("<a href=\"{}\">{src}</a>", page.route()));
    }
    fs::write(app.join("index.html"), links)?;
    Ok(pages)
}

pub(super) fn verify_staged(pages: &[Page<'_>], app: &Path) -> Result {
    let plan: Plan = serde_json::from_value(evidence::from_str(PLAN)?)?;
    bytes(app, HARNESS, &plan.testharness_sha256)?;
    for page in pages {
        bytes(app, &page.source.source, &page.expected.sha256)?;
        bytes(app, &page.route()[1..], &digest(page.wrapper.as_bytes()))?;
        if let Some(entry) = &page.entry {
            bytes(app, &entry.path, &digest(entry.script.as_bytes()))?;
        }
    }
    Ok(())
}

pub(super) fn check_names(expected: &Expected, names: &[&str]) -> Result {
    if names.len() != expected.subtests
        || names.iter().any(|n| n.is_empty())
        || names.iter().collect::<Set<_>>().len() != names.len()
        || digest(&serde_json::to_vec(names)?) != expected.names_sha256
    {
        return Err("missing, duplicate, changed or reordered WPT subtest".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        serde_json::from_value(evidence::from_str(PLAN).expect("unique keys")).expect("pins")
    }

    fn sources() -> Vec<Source> {
        plan()
            .tests
            .into_keys()
            .map(|source| {
                let stem = source.strip_suffix(".js").expect(".any.js");
                let urls = vec![format!("/{stem}.html"), format!("/{stem}.worker.html")];
                Source {
                    kind: "testharness".into(),
                    source,
                    git_blob: "a".repeat(40),
                    specs: Set::from(["URL".into()]),
                    excluded_by: Set::new(),
                    urls,
                }
            })
            .collect()
    }

    #[test]
    fn selection_keeps_the_distinct_worker_routes() {
        let sources = sources();
        let staged = pages(&sources, plan(), Realm::Window).expect("complete source selection");
        assert_eq!(staged.len(), 11);
        assert_eq!(
            staged.iter().map(|p| p.expected.subtests).sum::<usize>(),
            98
        );
        assert!(staged.iter().all(|p| {
            p.worker != p.window
                && p.route() == p.window
                && p.entry.is_none()
                && p.wrapper
                    .contains(&format!(r#"src="/{}""#, p.source.source))
        }));
        assert_eq!(staged[0].wrapper.matches("<script src=").count(), 2);
    }

    #[test]
    fn workers_load_the_original_test_only_inside_the_classic_worker() {
        let sources = sources();
        let staged = pages(&sources, plan(), Realm::Worker).expect("worker selection");
        assert_eq!(staged.len(), 11);
        assert_eq!(
            staged.iter().map(|p| p.expected.subtests).sum::<usize>(),
            98
        );
        for page in staged {
            let stem = page.source.source.strip_suffix(".js").expect("JS source");
            let (_, name) = stem.rsplit_once('/').expect("directory");
            let entry = page.entry.as_ref().expect("dedicated worker");
            assert_eq!(page.route(), format!("/{stem}.worker.html"));
            assert_eq!(entry.path, format!("{stem}.worker.js"));
            assert_eq!(
                entry.script,
                format!(
                    "importScripts(\"/resources/testharness.js\");\nimportScripts(\"./{name}.js\");\ndone();\n"
                )
            );
            let html = &page.wrapper;
            assert_eq!(html.matches("<script").count(), 2);
            assert_eq!(html.matches("<script src=").count(), 1);
            assert!(html.contains(r#"<script src="/resources/testharness.js"></script>"#));
            assert!(html.contains(&format!(r#"new Worker("./{name}.worker.js")"#)));
            assert!(!html.contains(".any.js") && !html.contains("testharnessreport"));
            let listen = html
                .find("worker.addEventListener")
                .expect("message listener");
            let invalidate = html
                .find(r#"removeAttribute("data-worker")"#)
                .expect("invalidate a stale collection on any delivery");
            let collect = html
                .find("fetch_tests_from_worker(worker).then(")
                .expect("collection");
            let publish = html
                .find(r#"setAttribute("data-worker""#)
                .expect("observations");
            assert!(listen < invalidate && invalidate < collect && collect < publish);
        }
    }

    #[test]
    fn stale_incomplete_or_expanded_sources_require_review() {
        for realm in [Realm::Window, Realm::Worker] {
            let mut rows = sources();
            let mut stale = plan();
            stale.commit.push('0');
            assert!(pages(&rows, stale, realm).is_err());
            assert!(pages(&rows[1..], plan(), realm).is_err());
            rows[0].urls.pop();
            assert!(pages(&rows, plan(), realm).is_err());
            rows[0].urls.push("/changed".into());
            assert!(pages(&rows, plan(), realm).is_err());
            let mut rows = sources();
            rows[0].urls.push("/variant".into());
            assert!(pages(&rows, plan(), realm).is_err());
            let mut rows = sources();
            rows.extend(sources());
            assert!(pages(&rows, plan(), realm).is_err());
        }
    }

    #[test]
    fn checked_inputs_cannot_be_substituted() {
        let path = "Cargo.toml";
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let data = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
        assert_eq!(
            bytes(root, path, &digest(data)).expect("pinned bytes"),
            data
        );
        assert!(bytes(root, path, &digest(b"different")).is_err());
    }
}
