//! Put the pages, the demo and the installer into one fresh directory. The static pages name the
//! release that the install command fetches.
use super::{evidence, required, rows, string};
use crate::{Result, args::Args, command, files};
use regex::Regex;
use serde_json::Value;
use std::{collections::BTreeSet, env, fs, path::Path, process::Command, time::Duration};

const MARKER: &str = "data-install-ref>main</span>";

fn check_states(directory: &Path) -> Result {
    let graph: Value = files::json(&directory.join("graph.json"))?;
    for viewport in rows(&graph, "viewportModels")? {
        let mut seen = BTreeSet::new();
        for entry in rows(viewport, "stateModels")? {
            let (state, id) = (string(entry, "state")?, string(entry, "screenId")?);
            ensure!(seen.insert((state, id)), "Duplicate state entry");
            let width = viewport["width"].as_u64().ok_or("Missing viewport width")?;
            let name = evidence::state_file(width, state, id);
            ensure!(
                entry["expandedModel"] == *name,
                "Unexpected state file {}",
                entry["expandedModel"]
            );
            let source: Value = files::json(&directory.join("source-model.json"))?;
            let screen = required(&source, "screens")?
                .iter()
                .find(|screen| screen["id"] == *id)
                .ok_or("Missing state screen")?;
            evidence::check_state_bytes(
                screen,
                &files::read(&directory.join(name))?,
                string(entry, "sha256")?,
            )?;
        }
    }
    Ok(())
}

fn stage(root: &Path, destination: &Path, source_only: bool) -> Result<String> {
    let install = root.join("scripts/install");
    let reference = command::output(
        Command::new("sh")
            .arg(&install)
            .arg("--print-ref")
            .current_dir(root),
        Duration::from_secs(60),
        4096,
    )?;
    let reference = reference.trim();
    fs::create_dir_all(destination)?;
    ensure!(
        fs::read_dir(destination)?.next().is_none(),
        "Pages destination must be empty"
    );
    files::copy_tree(&root.join("site/dist"), destination)?;
    if !source_only {
        files::copy_tree(&root.join("site/demo"), &destination.join("demo"))?;
        let archive = destination.join("demo/archive");
        let runs: Vec<Value> = files::json(&archive.join("runs.json"))?;
        ensure!(!runs.is_empty(), "Expected a nonempty Pages manifest");
        for run in runs {
            if run["captureOnly"] != true && run["comparisonOnly"] != true {
                check_states(&archive.join(run["key"].as_str().ok_or("Missing run key")?))?;
            }
        }
    }
    fs::copy(install, destination.join("install"))?;
    let guide = Regex::new(r#"(data-install-guide\s+href="[^"]+/blob/)main(/README\.md")"#)?;
    for entry in fs::read_dir(destination)? {
        let path = entry?.path();
        if path.extension().is_none_or(|extension| extension != "html") {
            continue;
        }
        let html = String::from_utf8(files::read(&path)?)?;
        let html = guide.replace(&html, |found: &regex::Captures| {
            format!("{}{reference}{}", &found[1], &found[2])
        });
        ensure!(
            html.matches(MARKER).count() == 1,
            "{} needs one default install ref",
            path.display()
        );
        fs::write(
            &path,
            html.replace(MARKER, &format!("data-install-ref>{reference}</span>")),
        )?;
    }
    Ok(reference.to_owned())
}

pub(crate) fn run(args: &[String]) -> Result {
    let args = Args::parse(args, &[], &["source-only"])?;
    let [target] = &args.rest[..] else {
        return Err(format!("Pass a fresh output directory\n{}", crate::USAGE).into());
    };
    let root = env::current_dir()?;
    let reference = stage(&root, &root.join(target), args.flag("source-only"))?;
    println!("Pages install ref: {reference}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{check_states, stage};
    use serde_json::{Value, json};
    use std::fs;

    #[test]
    fn a_malformed_state_list_cannot_skip_its_evidence() {
        let directory = tempfile::tempdir().expect("directory");
        let check = |graph: &Value| {
            fs::write(directory.path().join("graph.json"), graph.to_string()).expect("graph");
            check_states(directory.path())
        };
        for graph in [
            json!({}),
            json!({"viewportModels":null}),
            json!({"viewportModels":[]}),
            json!({"viewportModels":[{"width":390}]}),
            json!({"viewportModels":[{"width":390,"stateModels":null}]}),
            json!({"viewportModels":[{"width":390,"stateModels":[]}]}),
        ] {
            check(&graph).expect("no states");
        }
        for graph in [json!(null), json!([]), json!("graph")] {
            check(&graph).expect_err("refusal");
        }
        for malformed in [
            json!({}),
            json!("state"),
            json!(1),
            json!(false),
            json!([null]),
            json!([[]]),
        ] {
            for graph in [
                json!({"viewportModels":malformed}),
                json!({"viewportModels":[{"width":390,"stateModels":malformed}]}),
            ] {
                let error = check(&graph).expect_err("refusal").to_string();
                assert!(error.contains("Expected a list"), "{graph}: {error}");
            }
        }
    }

    #[test]
    fn a_state_entry_without_a_string_name_is_refused() {
        let directory = tempfile::tempdir().expect("directory");
        let put = |name: &str, value: &Value| {
            fs::write(directory.path().join(name), value.to_string()).expect("file");
        };
        // The file name matches an empty string, which another value must not stand for.
        put("source-model.json", &json!({"screens":[{"id":""}]}));
        let name = super::evidence::state_file(390, "", "");
        put(&name, &json!({}));
        let entry = json!({"state":"","screenId":"","sha256":"","expandedModel":name});
        for key in ["state", "screenId", "sha256"] {
            for value in [None, Some(Value::Null), Some(json!(1)), Some(json!([]))] {
                let mut entry = entry.clone();
                match value {
                    Some(value) => entry[key] = value,
                    None => drop(entry.as_object_mut().expect("entry").remove(key)),
                }
                put(
                    "graph.json",
                    &json!({"viewportModels":[{"width":390,"stateModels":[entry]}]}),
                );
                let error = check_states(directory.path())
                    .expect_err("refusal")
                    .to_string();
                assert_eq!(error, format!("Expected a string {key}"), "{entry}");
            }
        }
    }

    #[test]
    fn staging_is_explicit_and_never_copies_a_partial_demo() {
        let directory = tempfile::tempdir().expect("directory");
        let root = directory.path();
        let put = |name: &str, text: &str| {
            let file = root.join(name);
            fs::create_dir_all(file.parent().expect("parent")).expect("directory");
            fs::write(file, text).expect("file");
        };
        put("scripts/install", "echo v1.2.3\n");
        put(
            "site/dist/index.html",
            r#"<a data-install-guide href="https://example.invalid/blob/main/README.md"></a><span data-install-ref>main</span>"#,
        );
        let run = |name: &str, source_only| stage(root, &root.join(name), source_only);
        assert_eq!(run("source", true).expect("staged"), "v1.2.3");
        let page = fs::read_to_string(root.join("source/index.html")).expect("page");
        assert!(page.contains(">v1.2.3<") && page.contains("/blob/v1.2.3/README.md"));
        assert!(run("source", true).is_err());
        assert!(run("missing", false).is_err());
        put("site/demo/archive/runs.json", "[]");
        assert!(run("empty", false).is_err());
        run("isolated", true).expect("staged");
        assert!(!root.join("isolated/demo").exists());
        put("site/demo/archive/runs.json", r#"[{"key":"workspace"}]"#);
        assert!(run("missing-graph", false).is_err());
        put("site/dist/other.html", "no marker");
        assert!(run("unmarked", true).is_err());
    }
}
