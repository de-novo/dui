use super::{NPM, Review, path};
use crate::Result;
use serde_json::{Map, Value};
use std::{collections::HashSet, fs};

pub(super) fn lightning(name: &str) -> bool {
    name == "lightningcss"
        || name.strip_prefix("lightningcss-").is_some_and(|suffix| {
            !suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

pub(super) fn keys<'a>(entry: &'a Value, key: &str) -> impl Iterator<Item = &'a str> {
    entry[key]
        .as_object()
        .into_iter()
        .flat_map(|o| o.keys().map(String::as_str))
}

pub(super) fn dependencies(entry: &Value) -> impl Iterator<Item = &str> {
    ["dependencies", "optionalDependencies", "peerDependencies"]
        .into_iter()
        .flat_map(|k| keys(entry, k))
}

fn name<'a>(key: &'a str, pkg: &'a Value) -> &'a str {
    pkg["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| key.rsplit("node_modules/").next().unwrap_or(key))
}

fn resolve<'a>(packages: &'a Map<String, Value>, mut parent: &str, dep: &str) -> Option<&'a str> {
    loop {
        let key = if parent.is_empty() {
            format!("node_modules/{dep}")
        } else {
            format!("{parent}/node_modules/{dep}")
        };
        if let Some((key, _)) = packages.get_key_value(&key) {
            return Some(key);
        }
        if parent.is_empty() {
            return None;
        }
        parent = parent.rsplit_once("/node_modules/").map_or("", |(p, _)| p);
    }
}

fn runtime<'a>(packages: &'a Map<String, Value>, manifest: &Value) -> HashSet<&'a str> {
    let mut seen = HashSet::new();
    let root = packages.get("").unwrap_or(&Value::Null);
    let mut pending = dependencies(root)
        .chain(dependencies(manifest))
        .filter_map(|dep| resolve(packages, "", dep))
        .collect::<Vec<_>>();
    while let Some(key) = pending.pop() {
        if !seen.insert(key) || packages[key]["link"] == true {
            continue;
        }
        pending.extend(dependencies(&packages[key]).filter_map(|dep| resolve(packages, key, dep)));
    }
    seen
}

fn validate(root: &str, lock: &Value, manifest: &Value, review: &mut Review) {
    let Some(packages) = lock["packages"].as_object() else {
        review
            .failures
            .push(format!("{root}: package-lock.json has no packages map"));
        return;
    };
    let linked = runtime(packages, manifest);
    let direct = dependencies(manifest)
        .chain(keys(manifest, "devDependencies"))
        .collect::<HashSet<_>>();
    for name in dependencies(manifest).filter(|s| lightning(s)) {
        review.failures.push(format!("{root}: build-only exception '{name}' must not appear in package.json runtime dependencies"));
    }
    for name in keys(manifest, "devDependencies").filter(|s| lightning(s)) {
        review.failures.push(format!("{root}: build-only exception '{name}' must be transitive-only, not a direct devDependency"));
    }
    let mut has_builder = false;
    for (key, entry) in packages {
        if key.is_empty()
            || entry["link"] == true
            || (!key.contains("node_modules/") && entry.get("resolved").is_none())
        {
            continue;
        }
        let name = name(key, entry);
        let dev = entry["dev"] == true;
        has_builder |= dev && matches!(name, "vite" | "tailwindcss" | "@tailwindcss/vite");
        let location = format!(
            "{root}: {name} {}",
            entry["version"].as_str().unwrap_or("unknown")
        );
        let id = if lightning(name) {
            "lightningcss"
        } else {
            name
        };
        let exception = NPM.iter().find(|e| e.name == id);
        if !review.license(&location, entry["license"].as_str(), exception) {
            continue;
        }
        let Some(spec) = exception else { continue };
        let scope = match spec.name {
            "lightningcss" => true,
            "lru-cache" => matches!(root, "." | "site"),
            _ => root == "site",
        };
        if !entry["resolved"]
            .as_str()
            .is_some_and(|s| s.starts_with("https://registry.npmjs.org/"))
        {
            review.failures.push(format!(
                "{location} is an exception but not an unmodified npm registry copy"
            ));
        } else if !scope {
            review.failures.push(format!(
                "{location} is an exception scoped outside '{root}'"
            ));
        } else if direct.contains(name) {
            review.failures.push(format!(
                "{location} must be transitive-only, not a direct dependency in package.json"
            ));
        } else if !dev || linked.contains(key.as_str()) {
            review.failures.push(format!(
                "{location} is a build-only exception but is reachable at runtime"
            ));
        } else {
            review.used.insert(spec.name);
        }
    }
    if review.used.contains("lightningcss") && !has_builder {
        review.failures.push(format!("{root}: lightningcss exception is only permitted as a transitive dev dependency of Vite or Tailwind"));
    }
}

fn guarded(config: &str) -> bool {
    config.contains("generateBundle")
        && config.contains("lightningcss")
        && (config.contains("this.error") || config.contains("throw new Error"))
}

pub(super) fn check(root: &str, review: &mut Review) -> Result {
    let file = path(root, "package.json");
    let manifest = if file.exists() {
        serde_json::from_slice(&fs::read(file)?)?
    } else {
        Value::Null
    };
    let lock = serde_json::from_slice(&fs::read(path(root, "package-lock.json"))?)?;
    validate(root, &lock, &manifest, review);
    if review.used.contains("lightningcss") {
        for ext in ["ts", "mts", "js", "mjs"] {
            let file = path(root, &format!("vite.config.{ext}"));
            if !file.exists() {
                continue;
            }
            if !guarded(&fs::read_to_string(&file)?) {
                review.failures.push(format!("{}: Vite config using lightningcss must guard browser bundles against including lightningcss",file.display()));
            }
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scoped_nested_and_aliased_packages() {
        for key in ["node_modules/a", "node_modules/b/node_modules/a", "a"] {
            assert_eq!(name(key, &Value::Null), "a")
        }
        assert_eq!(name("node_modules/@org/a", &Value::Null), "@org/a");
        assert_eq!(name("node_modules/a", &json!({"name":"b"})), "b");
    }

    #[test]
    fn denied_or_invalid_licenses() {
        for license in [
            json!("GPL-3.0"),
            json!("AGPL-3.0"),
            json!("LGPL-3.0"),
            json!("Proprietary"),
            json!("MPL-2.0"),
            Value::Null,
            json!(""),
            json!("MIT OR"),
        ] {
            let mut r = Review::default();
            validate(
                ".",
                &json!({"packages":{"node_modules/a":{"license":license}}}),
                &Value::Null,
                &mut r,
            );
            assert_eq!(r.failures.len(), 1);
        }
    }

    #[test]
    fn scoped_exceptions() {
        let entry = json!({"dev":true,"license":"BlueOak-1.0.0","resolved":"https://registry.npmjs.org/lru-cache"});
        for dir in [".", "site", "packages/db"] {
            let mut r = Review::default();
            validate(
                dir,
                &json!({"packages":{"node_modules/lru-cache":entry}}),
                &Value::Null,
                &mut r,
            );
            assert_eq!(r.used.contains("lru-cache"), dir != "packages/db");
            assert_eq!(r.failures.len(), usize::from(dir == "packages/db"));
        }
    }

    #[test]
    fn lightningcss_requires_transitive_build_only_registry_dependency() {
        let lock = json!({"packages":{"node_modules/vite":{"dev":true,"license":"MIT"},
           "node_modules/lightningcss":{"dev":true,"license":"MPL-2.0","resolved":"https://registry.npmjs.org/lightningcss"}}});
        let check = |lock: &Value, manifest: &Value| {
            let mut r = Review::default();
            validate(".", lock, manifest, &mut r);
            r.failures
        };
        assert!(check(&lock, &Value::Null).is_empty());
        for group in [
            "dependencies",
            "devDependencies",
            "optionalDependencies",
            "peerDependencies",
        ] {
            assert!(!check(&lock, &json!({(group):{"lightningcss":"1"}})).is_empty());
        }
        for (field, v) in [("dev", json!(false)), ("resolved", json!("file:x"))] {
            let mut invalid = lock.clone();
            invalid["packages"]["node_modules/lightningcss"][field] = v;
            assert!(!check(&invalid, &Value::Null).is_empty());
        }
        let mut reachable = lock.clone();
        reachable["packages"]["node_modules/vite"]["dependencies"] = json!({"lightningcss":"1"});
        assert!(!check(&reachable, &json!({"dependencies":{"vite":"1"}})).is_empty());
        assert!(guarded("generateBundle lightningcss this.error"));
        assert!(!guarded("generateBundle"));
    }

    #[test]
    fn example_fails_if_checked_directly() -> Result {
        let lock = serde_json::from_str(include_str!(
            "../../../../examples/locale-products/package-lock.json"
        ))?;
        let mut review = Review::default();
        validate("examples/locale-products", &lock, &Value::Null, &mut review);
        assert_eq!(review.failures.len(), 15);
        Ok(())
    }
}

#[test]
fn permissive_npm_entries_and_links() -> Result {
    let lock = serde_json::json!({"packages":{"":{},"packages/a":{},"node_modules/link":{"link":true},"node_modules/a":{"license":"(MIT OR GPL-3.0) AND ISC"},"node_modules/@org/b":{"license":"BSD-2-Clause"}}});
    let mut review = Review::default();
    validate(".", &lock, &Value::Null, &mut review);
    assert_eq!(review.checked, 2);
    assert!(review.failures.is_empty());
    Ok(())
}
