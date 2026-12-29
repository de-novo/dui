//! `cargo test` builds examples without running their tests. Require a command
//! for every workspace example that has tests, and accept only arguments that
//! keep them all running. Test files outside an examples folder and separate
//! Cargo workspaces are not covered.
use crate::{Result, output, rust_sources};
use regex::Regex;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const WORKFLOW: &str = ".github/workflows/style.yml";

// Filters that leave out only tests `dui-render-browserless` also compiles.
const FILTERED: [(&str, &str, &str); 2] = [
    ("dui-check", "worker-rules", "bindings::"),
    ("dui-check", "capture-chrome-reference", "--skip inputs::"),
];

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}
#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    targets: Vec<Target>,
}
#[derive(Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
    src_path: PathBuf,
    test: bool,
}

pub(super) fn check() -> Result {
    let json = output(Command::new("cargo").args([
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version=1",
    ]))?;
    let commands = commands(&fs::read_to_string(WORKFLOW)?)?;
    let mut missing = BTreeSet::new();
    for package in serde_json::from_str::<Metadata>(&json)?.packages {
        missing.extend(unrun(&package, &commands)?);
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Nothing runs the tests of these examples. Add `cargo test --locked -p PACKAGE --example NAME` to {WORKFLOW}. Keep a test that needs a browser, SDK or other host ignored with a reason.\n{}",
        missing.into_iter().collect::<Vec<_>>().join("\n")
    )
    .into())
}

// Package and example of each command that runs the ordinary tests. A spelling
// this does not recognize is reported as missing instead of being trusted.
fn commands(workflow: &str) -> Result<BTreeSet<(String, String)>> {
    let command = Regex::new(
        r"(?m)^\s*(?:- )?(?:run: )?(?:\w+=\S+ )*cargo test --locked -p (\S+) --example (\S+)(?: -- (.+))?$",
    )?;
    let complete = Regex::new(r"^(?:--test-threads=\d+|--include-ignored)$")?;
    Ok(command
        .captures_iter(workflow)
        .filter(|c| {
            c.get(3).is_none_or(|args| {
                args.as_str().split(' ').all(|arg| complete.is_match(arg))
                    || FILTERED.contains(&(&c[1], &c[2], args.as_str()))
            })
        })
        .map(|c| (c[1].to_owned(), c[2].to_owned()))
        .collect())
}

fn unrun(package: &Package, commands: &BTreeSet<(String, String)>) -> Result<BTreeSet<String>> {
    let root = package
        .manifest_path
        .parent()
        .ok_or("manifest has no directory")?;
    let dir = root.join("examples");
    let mut missing = BTreeSet::new();
    if !dir.is_dir() {
        return Ok(missing);
    }
    let has_test = Regex::new(r"(?m)^(?:[^/\n]|/[^/\n])*#\[(?:\w+::)*test\b")?;
    let mut examples = Vec::new();
    for target in &package.targets {
        if target.kind.iter().any(|kind| kind == "example") {
            examples.push((target, fs::read_to_string(&target.src_path)?));
        }
    }
    for file in rust_sources(&dir)? {
        let source = fs::read_to_string(&file)?;
        if !has_test.is_match(&source) {
            continue;
        }
        // A folder with its own target belongs to that target. Another folder
        // belongs to the examples that name it in a module path.
        let entry = file.strip_prefix(&dir)?.iter().next().ok_or("empty path")?;
        let folder = format!("#[path = \"{}/", Path::new(entry).display());
        let own = |target: &Target| target.src_path.starts_with(dir.join(entry));
        let has_own = examples.iter().any(|(target, _)| own(target));
        let owners: Vec<_> = examples
            .iter()
            .filter(|(target, text)| own(target) || (!has_own && text.contains(&folder)))
            .map(|(target, _)| *target)
            .collect();
        let runs = |target: &&Target| {
            target.test || commands.contains(&(package.name.clone(), target.name.clone()))
        };
        if owners.iter().any(runs) {
            continue;
        }
        let names: Vec<_> = owners.iter().map(|target| target.name.as_str()).collect();
        missing.insert(if names.is_empty() {
            format!("{}: no example includes {}", package.name, file.display())
        } else {
            format!("{}: {}", package.name, names.join(" or "))
        });
    }
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_commands_that_run_ordinary_tests_count() {
        let found = commands(
            "        run: cargo test --locked -p a --example plain\n\
             \x20     - run: cargo test --locked -p a --example threads -- --test-threads=1\n\
             \x20         DUI_BIN=\"$PWD/dui\" cargo test --locked -p a --example all -- --include-ignored\n\
             \x20         cargo test --locked -p a --example host -- --ignored\n\
             \x20         cargo test --locked -p a --example filter -- no_such_test\n\
             \x20         cargo test --locked -p a --example skip -- --skip tests\n\
             \x20         cargo test --locked -p a --example list -- --list\n\
             \x20         cargo test --locked -p a --example hidden || true\n\
             \x20         cargo test --locked -p a --example worker-rules -- bindings::\n\
             \x20         cargo test --locked -p dui-check --example worker-rules -- bindings::\n\
             \x20         # cargo test --locked -p a --example comment\n\
             \x20         cargo run --locked -p a --example tool\n\
             \x20         cargo test --locked -p a --example built --no-run\n",
        )
        .expect("commands");
        let names: Vec<_> = found.iter().map(|(_, name)| name.as_str()).collect();
        assert_eq!(names, ["all", "plain", "threads", "worker-rules"]);
    }

    #[test]
    fn each_example_with_tests_needs_a_command() {
        let root = tempfile::tempdir().expect("directory");
        let examples = root.path().join("examples");
        let test = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn works() {}\n}\n";
        for (file, text) in [
            ("single.rs", test),
            (
                "quiet.rs",
                "// #[test]\nfn main() { println!(\"folder/part\"); }\n",
            ),
            (
                "inline.rs",
                "mod tests { #[tokio::test] async fn works() {} }\n",
            ),
            ("folder/main.rs", "mod part;\n"),
            ("folder/part.rs", test),
            ("linked.rs", "#[path = \"shared/part.rs\"]\nmod part;\n"),
            ("shared/part.rs", test),
            ("orphan/part.rs", test),
        ] {
            let path = examples.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            fs::write(path, text).expect("source");
        }
        let target = |name: &str, file: &str, test| Target {
            name: name.into(),
            kind: vec!["example".into()],
            src_path: examples.join(file),
            test,
        };
        let mut package = Package {
            name: "a".into(),
            manifest_path: root.path().join("Cargo.toml"),
            targets: vec![
                target("single", "single.rs", false),
                target("quiet", "quiet.rs", false),
                target("inline", "inline.rs", false),
                target("folder", "folder/main.rs", false),
                target("linked", "linked.rs", false),
            ],
        };
        let missing = unrun(&package, &BTreeSet::new()).expect("check");
        assert_eq!(missing.len(), 5);
        for name in ["a: single", "a: inline", "a: folder", "a: linked"] {
            assert!(missing.contains(name), "{name}");
        }
        fs::remove_dir_all(examples.join("orphan")).expect("remove");
        package.targets[0].test = true;
        let names = ["inline", "linked", "quiet"].map(|name| ("a".to_owned(), name.to_owned()));
        assert_eq!(
            unrun(&package, &names.into()).expect("check"),
            BTreeSet::from(["a: folder".to_owned()])
        );
        let run = ["inline", "folder", "linked"].map(|name| ("a".to_owned(), name.to_owned()));
        assert_eq!(
            unrun(&package, &run.into()).expect("check"),
            BTreeSet::new()
        );
    }
}
