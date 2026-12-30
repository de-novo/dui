//! Every dependency of a workspace crate takes its version from the root manifest.
use crate::{Package, Result};
use std::{collections::BTreeSet, fs};

/// The table of a dependency and its key there: `target`, `kind` and name.
type Key = (Option<String>, String, String);

/// Fails for a dependency that Cargo reports and the manifest does not visibly inherit. A notation
/// that [`inherited`] cannot read therefore fails too, and is never passed over.
pub fn check(workspace: &[Package]) -> Result {
    for package in workspace {
        let path = &package.manifest_path;
        missing(package, &fs::read_to_string(path)?).map_err(|name| {
            format!(
                "{}: inherit {name} from workspace.dependencies",
                path.display()
            )
        })?;
    }
    Ok(())
}

fn missing(package: &Package, manifest: &str) -> std::result::Result<(), String> {
    let inherited = inherited(manifest);
    for dependency in &package.dependencies {
        let kind = match dependency.kind.as_deref() {
            None => "dependencies".to_owned(),
            Some(kind) => format!("{kind}-dependencies"),
        };
        // The key is the new name of a renamed package.
        let name = dependency.rename.as_ref().unwrap_or(&dependency.name);
        let key = (dependency.target.clone(), kind, name.clone());
        if !inherited.contains(&key) {
            let target = dependency.target.as_ref();
            let target = target.map(|target| format!(" for {target}"));
            return Err(format!("{name} ({}{})", key.1, target.unwrap_or_default()));
        }
    }
    Ok(())
}

/// The dependencies with `workspace = true`, written as `NAME.workspace = true`, as
/// `NAME = { workspace = true }` or as a table of their own.
fn inherited(manifest: &str) -> BTreeSet<Key> {
    let mut found = BTreeSet::new();
    let mut table = Vec::new();
    for line in manifest.lines() {
        let line = pieces(line, '#').swap_remove(0).trim();
        if let Some(header) = line.strip_prefix('[') {
            // An array of tables keeps its second bracket and matches nothing.
            table = keys(header.strip_suffix(']').unwrap_or_default());
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let mut path = table.clone();
        path.extend(keys(key));
        let value = value.trim();
        if value.starts_with('{') && value.contains('}') && inline(value) {
            path.push("workspace".to_owned());
        } else if value != "true" {
            continue;
        }
        let (target, rest) = match path.as_slice() {
            [first, target, rest @ ..] if first == "target" => (Some(target.clone()), rest),
            rest => (None, rest),
        };
        if let [kind, name, last] = rest
            && last == "workspace"
        {
            found.insert((target, kind.clone(), name.clone()));
        }
    }
    found
}

/// Whether an inline table has `workspace = true` itself, not in a text or in a table inside.
fn inline(value: &str) -> bool {
    let body = value.trim_start_matches('{').trim_end_matches('}');
    !body.contains(['{', '}'])
        && pieces(body, ',').into_iter().any(|entry| {
            entry
                .split_once('=')
                .is_some_and(|(key, value)| key.trim() == "workspace" && value.trim() == "true")
        })
}

fn keys(path: &str) -> Vec<String> {
    let bare = |key: &str| key.trim().trim_matches(['"', '\'']).to_owned();
    pieces(path, '.').into_iter().map(bare).collect()
}

/// Splits at a character outside quotes. There is always a first piece.
fn pieces(text: &str, at: char) -> Vec<&str> {
    let mut quote = None;
    text.split(|now: char| {
        match quote {
            None if now == at => return true,
            None if matches!(now, '"' | '\'') => quote = Some(now),
            Some(open) if now == open => quote = None,
            None | Some(_) => {}
        }
        false
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A package with one dependency `one`, and what the check says about this manifest.
    fn verdict(kind: &str, target: &str, manifest: &str) -> std::result::Result<(), String> {
        let package = format!(
            r#"{{"name":"a","version":"1","dependencies":[{{"name":"one","kind":{kind},"target":{target}}}]}}"#
        );
        missing(
            &serde_json::from_str(&package).expect("a package"),
            manifest,
        )
    }

    const TARGET: &str = r#""cfg(target_os = \"macos\")""#;

    #[test]
    fn each_kind_of_dependency_has_to_inherit() {
        for (kind, table) in [
            ("null", "dependencies"),
            (r#""build""#, "build-dependencies"),
            (r#""dev""#, "dev-dependencies"),
        ] {
            for (target, table, shown) in [
                ("null", table.to_owned(), format!("one ({table})")),
                (
                    TARGET,
                    format!("target.'cfg(target_os = \"macos\")'.{table}"),
                    format!("one ({table} for cfg(target_os = \"macos\"))"),
                ),
            ] {
                for good in [
                    "one.workspace = true",
                    "one = { workspace = true, features = [\"a\", \"b\"] } # why",
                    "\"one\" = { features = [], workspace = true }",
                ] {
                    let manifest = format!("[{table}]\n{good}\n");
                    assert_eq!(verdict(kind, target, &manifest), Ok(()), "{manifest}");
                }
                let own = format!("[{table}.one]\nworkspace = true\n");
                assert_eq!(verdict(kind, target, &own), Ok(()), "{own}");
                for bad in [
                    "one = \"1\"",
                    "one = { version = \"1\" }",
                    "one = { path = \"../one\", features = [\"workspace = true\"] }",
                    "one = { version = \"1\" } # workspace = true",
                    "# one.workspace = true",
                    "one.workspace = false",
                    "two.workspace = true",
                ] {
                    let manifest = format!("[{table}]\n{bad}\n");
                    assert_eq!(
                        verdict(kind, target, &manifest),
                        Err(shown.clone()),
                        "{manifest}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_dependency_inherits_in_its_own_table() {
        let elsewhere = "[dependencies]\none.workspace = true\n[package.metadata.x]\n";
        assert!(verdict("null", "null", elsewhere).is_ok());
        assert!(verdict(r#""dev""#, "null", elsewhere).is_err());
        assert!(verdict("null", TARGET, elsewhere).is_err());
        let other = "[target.'cfg(unix)'.dependencies]\none.workspace = true\n";
        assert!(verdict("null", TARGET, other).is_err());
    }

    #[test]
    fn a_renamed_package_is_found_by_its_new_name() {
        let package: Package = serde_json::from_str(
            r#"{"name":"a","version":"1","dependencies":[{"name":"one","rename":"uno","kind":null}]}"#,
        )
        .expect("a package");
        assert!(missing(&package, "[dependencies]\nuno.workspace = true\n").is_ok());
        assert!(missing(&package, "[dependencies]\none.workspace = true\n").is_err());
    }
}
