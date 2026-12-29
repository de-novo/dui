//! Where the time of a run on jsdom goes, from the CPU profiles of Node.
use crate::Result;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

/// The first line of each source file in a bundle that esbuild did not minify.
pub fn sources(bundle: &str) -> Vec<(u64, String)> {
    let mut all = Vec::new();
    for (at, line) in (0..).zip(bundle.lines()) {
        let source = line.strip_prefix("// ").filter(|name| {
            let known = ["adapters/", "node_modules/", "../", "rules/"];
            !name.contains(' ') && known.iter().any(|start| name.starts_with(start))
        });
        all.extend(source.map(|name| (at, name.to_owned())));
    }
    all
}

/// Names the part that one sample belongs to. `stack` has the source file and the function of each
/// frame, the innermost first.
fn area(stack: &[(&str, &str)]) -> String {
    match stack.first() {
        Some((_, "(garbage collector)")) => return "garbage collection".into(),
        Some((_, "(idle)" | "(program)")) => return "idle".into(),
        _ => {}
    }
    let library = |file: &str| file.contains("node_modules/");
    let used = stack.iter().any(|(file, _)| library(file));
    for (file, function) in stack {
        if *function == "exports.fetchStyleSheet" {
            return "jsdom reads the built style sheets".into();
        }
        if *file == "page" {
            let called = stack.iter().take_while(|(file, _)| *file != "page");
            let mut called = called.map(|(file, _)| file);
            let library = called.any(|file| library(file));
            return if library {
                "jsdom for the page"
            } else {
                "the page"
            }
            .into();
        }
        if let Some(own) = file.strip_prefix("adapters/") {
            let mut parts = own.split('/').skip(1);
            return format!("dui {}", parts.next().unwrap_or_default());
        }
    }
    if used { "loading jsdom" } else { "node" }.into()
}

/// Milliseconds of each part, over all the profiles in a folder. `page` is the folder of the built
/// page.
pub fn areas(folder: &Path, bundle: &Path, page: &Path) -> Result<BTreeMap<String, f64>> {
    let sources = sources(&fs::read_to_string(bundle)?);
    let bundle = bundle.display().to_string();
    let page = page.display().to_string();
    let mut all = BTreeMap::new();
    let mut runs = 0.0;
    for file in fs::read_dir(folder)? {
        let file = file?.path();
        // A run has another profile for the thread of Node's module hooks.
        if !file.display().to_string().ends_with(".0.001.cpuprofile") {
            continue;
        }
        runs += 1.0;
        let profile: Value = serde_json::from_slice(&fs::read(&file)?)?;
        let list = |name: &str| profile[name].as_array().into_iter().flatten();
        let mut frames = BTreeMap::new();
        let mut parents = BTreeMap::new();
        for node in list("nodes") {
            let id = node["id"].as_u64().unwrap_or_default();
            let frame = &node["callFrame"];
            let url = frame["url"].as_str().unwrap_or_default();
            let source = if url == "dui-runtime" || url.ends_with(&bundle) {
                let line = frame["lineNumber"].as_u64().unwrap_or_default();
                let at = sources.partition_point(|(first, _)| *first <= line);
                at.checked_sub(1).map_or("", |at| sources[at].1.as_str())
            } else if url.contains(&page) {
                "page"
            } else {
                url
            };
            let function = frame["functionName"].as_str().unwrap_or_default();
            frames.insert(id, (source, function));
            for child in node["children"].as_array().into_iter().flatten() {
                parents.insert(child.as_u64().unwrap_or_default(), id);
            }
        }
        for (sample, micros) in list("samples").zip(list("timeDeltas")) {
            let up = |id: &u64| parents.get(id).copied();
            let stack = std::iter::successors(sample.as_u64(), up);
            let stack: Vec<_> = stack.filter_map(|id| frames.get(&id).copied()).collect();
            *all.entry(area(&stack)).or_insert(0.0) += micros.as_f64().unwrap_or(0.0) / 1e3;
        }
    }
    all.values_mut().for_each(|time| *time /= runs);
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_belongs_to_the_code_that_asked_for_it() {
        let bundle =
            "x\n// adapters/a/style/b.mts\ny\n// a remark\n// ../node_modules/jsdom/c.js\n";
        let found = sources(bundle);
        assert_eq!(found[0], (1, "adapters/a/style/b.mts".to_owned()));
        assert_eq!((found.len(), found[1].0), (2, 4));
        let jsdom = ("../node_modules/jsdom/c.js", "f");
        let style = ("adapters/a/style/b.mts", "g");
        let page = ("page", "h");
        for (stack, name) in [
            (&[jsdom, style, page][..], "dui style"),
            (&[jsdom, page], "jsdom for the page"),
            (&[page, jsdom], "the page"),
            (&[jsdom], "loading jsdom"),
            (&[("", "(garbage collector)"), page], "garbage collection"),
        ] {
            assert_eq!(area(stack), name);
        }
    }
}
