//! Every local byte comes from a reviewed file. Only the two declared routes
//! for each plain .any.js test are in scope. The worker route stays unmeasured.
use super::{Result, Source, digest};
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
}

fn bytes(root: &Path, path: &str, expected: &str) -> Result<Vec<u8>> {
    let data = fs::read(root.join(path))?;
    if digest(&data) != expected {
        return Err(format!("unexpected WPT bytes for {path}").into());
    }
    Ok(data)
}

fn pages<'a>(sources: &'a [Source], plan: Plan) -> Result<Vec<Page<'a>>> {
    let meta = evidence::from_str(super::super::PIN)?;
    if plan.version != 1
        || meta["commit"] != plan.commit
        || plan.prefix.is_empty()
        || plan.tests.is_empty()
    {
        return Err("missing or mismatched Window test selection".into());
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
            return Err(format!("invalid WPT Window source {path}").into());
        }
        let stem = path.strip_suffix(".js").ok_or("invalid Window source")?;
        let window = format!("/{stem}.html");
        let worker = format!("/{stem}.worker.html");
        if source.urls.len() != 2
            || !source.urls.contains(&window)
            || !source.urls.contains(&worker)
        {
            return Err(format!("unreviewed WPT realms or variants for {path}").into());
        }
        let wrapper = format!(
            r#"<!doctype html><meta charset="utf-8"><title>WPT Window</title><body><div id="log"></div><script src="/{HARNESS}"></script><script src="/{path}"></script></body>"#
        );
        pages.push(Page {
            source,
            window,
            worker,
            expected,
            wrapper,
        });
    }
    if !selected.is_empty() {
        return Err("reviewed WPT file missing from the manifest".into());
    }
    Ok(pages)
}

pub(super) fn stage<'a>(sources: &'a [Source], root: &Path, app: &Path) -> Result<Vec<Page<'a>>> {
    let plan: Plan = serde_json::from_value(evidence::from_str(PLAN)?)?;
    if !sources
        .iter()
        .any(|s| s.source == HARNESS && s.kind == "support")
    {
        return Err("WPT harness missing from manifest".into());
    }
    let harness = bytes(root, HARNESS, &plan.testharness_sha256)?;
    let pages = pages(sources, plan)?;
    fs::create_dir_all(app.join("resources"))?;
    fs::write(app.join(HARNESS), harness)?;
    let mut links = String::from("<!doctype html><meta charset=\"utf-8\">");
    for page in &pages {
        let src = &page.source.source;
        let script = bytes(root, src, &page.expected.sha256)?;
        let file = app.join(src);
        fs::create_dir_all(file.parent().ok_or("invalid test location")?)?;
        fs::write(file, script)?;
        fs::write(app.join(&page.window[1..]), &page.wrapper)?;
        links.push_str(&format!("<a href=\"{}\">{src}</a>", page.window));
    }
    fs::write(app.join("index.html"), links)?;
    Ok(pages)
}

pub(super) fn verify_staged(pages: &[Page<'_>], app: &Path) -> Result {
    let plan: Plan = serde_json::from_value(evidence::from_str(PLAN)?)?;
    bytes(app, HARNESS, &plan.testharness_sha256)?;
    for page in pages {
        bytes(app, &page.source.source, &page.expected.sha256)?;
        bytes(app, &page.window[1..], &digest(page.wrapper.as_bytes()))?;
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
        let staged = pages(&sources, plan()).expect("complete source selection");
        assert_eq!(staged.len(), 11);
        assert_eq!(
            staged.iter().map(|p| p.expected.subtests).sum::<usize>(),
            98
        );
        assert!(staged.iter().all(|p| {
            p.worker != p.window
                && p.wrapper
                    .contains(&format!(r#"src="/{}""#, p.source.source))
        }));
        assert_eq!(staged[0].wrapper.matches("<script src=").count(), 2);
    }

    #[test]
    fn stale_incomplete_or_expanded_sources_require_review() {
        let mut rows = sources();
        let mut stale = plan();
        stale.commit.push('0');
        assert!(pages(&rows, stale).is_err());
        assert!(pages(&rows[1..], plan()).is_err());
        rows[0].urls.pop();
        assert!(pages(&rows, plan()).is_err());
        rows[0].urls.push("/changed".into());
        assert!(pages(&rows, plan()).is_err());
        let mut rows = sources();
        rows[0].urls.push("/variant".into());
        assert!(pages(&rows, plan()).is_err());
        let mut rows = sources();
        rows.extend(sources());
        assert!(pages(&rows, plan()).is_err());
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
