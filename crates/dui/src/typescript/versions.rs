//! Node resolves export maps. Rust reads manifests and owns version policy.
use super::*;

const CORE: &[(&str, u32)] = &[("react", 18), ("react-dom", 18), ("vite", 7)];
const BASELINES: &[(&str, u32)] = &[
    ("@tanstack/react-router", 1),
    ("@tanstack/react-start", 1),
    ("@tanstack/react-query", 5),
    ("zod", 4),
    ("zustand", 5),
    ("@reduxjs/toolkit", 2),
    ("jotai", 3),
    ("xstate", 5),
    ("react-hook-form", 7),
    ("valibot", 1),
    ("react-router", 7),
    ("react-router-dom", 7),
    ("next", 16),
    ("radix-ui", 1),
    ("@radix-ui/react-dialog", 1),
    ("@radix-ui/react-popover", 1),
    ("@radix-ui/react-tabs", 1),
    ("@radix-ui/react-accordion", 1),
    ("@radix-ui/react-select", 1),
    ("@radix-ui/react-dropdown-menu", 1),
    ("@radix-ui/react-switch", 1),
    ("@radix-ui/react-checkbox", 1),
    ("ink", 5),
    ("expo-router", 5),
];

fn major(version: &str) -> Option<u32> {
    let mut parts = version.split('.');
    let mut first = None;
    for _ in 0..3 {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        first.get_or_insert_with(|| part.parse().unwrap_or(u32::MAX));
    }
    if parts.next().is_some() {
        return None;
    }
    first
}

fn installed(name: &str, manifest: &Value, entry: &Value) -> Result<Option<String>, (u8, Value)> {
    let hidden = manifest["code"] == "ERR_PACKAGE_PATH_NOT_EXPORTED";
    let resolved = if hidden { entry } else { manifest };
    if resolved["code"] == "MODULE_NOT_FOUND" {
        return Ok(None);
    }
    let path = resolved["path"].as_str().ok_or_else(|| {
        failure(
            3,
            resolved["error"]
                .as_str()
                .unwrap_or("invalid package resolution"),
        )
    })?;
    let path = Path::new(path);
    let candidates = if hidden {
        path.parent()
            .into_iter()
            .flat_map(Path::ancestors)
            .take(8)
            .map(|dir| dir.join("package.json"))
            .collect()
    } else {
        vec![path.to_owned()]
    };
    for file in candidates {
        if hidden && !file.exists() {
            continue;
        }
        let bytes = fs::read(&file).map_err(|e| failure(3, &e.to_string()))?;
        let package: Value =
            serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
                .map_err(|e| failure(3, &e.to_string()))?;
        if (!hidden || package["name"] == name)
            && let Some(version) = package["version"].as_str()
        {
            return Ok(Some(version.to_owned()));
        }
    }
    Ok(None)
}

fn record(
    report: &mut Value,
    name: &str,
    version: &str,
    minimum: Option<u32>,
) -> Result<(), (u8, Value)> {
    let actual = major(version);
    if let Some(min) = minimum {
        if actual.is_none_or(|n| n < min) {
            return Err((
                4,
                json!({"status":"unsupported","reason":format!("{name} requires stable {min}.x+; found {version}")}),
            ));
        }
    } else if let Some((_, baseline)) = BASELINES.iter().find(|(package, _)| *package == name) {
        let note = match actual {
            None => Some(format!(
                "non-stable version; tested baseline is {baseline}.x+"
            )),
            Some(n) if n < *baseline => Some(format!(
                "below tested baseline {baseline}.x+; continuing via official compiler types"
            )),
            Some(_) => None,
        };
        if let Some(note) = note {
            if report["versionNotes"].is_null() {
                report["versionNotes"] = json!([]);
            }
            report["versionNotes"]
                .as_array_mut()
                .expect("notes")
                .push(json!({"package":name,"version":version,"note":note}));
        }
    }
    report["versions"][name] = version.into();
    Ok(())
}

pub(super) fn inspect(app: &Path, next: bool, rules: &[Value], dir: &Path) -> Reply {
    let mut packages: Vec<_> = CORE.iter().map(|&(name, min)| (name, Some(min))).collect();
    if next {
        packages.push(("next", Some(16)));
    }
    let mut extras: Vec<_> = BASELINES
        .iter()
        .map(|&(name, _)| name)
        .chain(rules.iter().filter_map(|r| r["package"].as_str()))
        .filter(|name| !packages.iter().any(|(core, _)| core == name))
        .collect();
    extras.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    extras.dedup();
    packages.extend(extras.into_iter().map(|name| (name, None)));
    let requests: Vec<_> = packages
        .iter()
        .flat_map(|(name, _)| [format!("{name}/package.json"), name.to_string()])
        .collect();
    let path = dir.join("resolve.json");
    fs::write(&path, json!(requests).to_string()).map_err(|e| failure(3, &e.to_string()))?;
    let output = Command::new("node")
        .args([
            "--input-type=module",
            "--eval",
            include_str!(concat!(env!("OUT_DIR"), "/typescript/version.mjs")),
        ])
        .arg(app)
        .arg(path)
        .output()
        .map_err(|e| failure(3, &e.to_string()))?;
    if !output.status.success() {
        return Err(failure(3, &String::from_utf8_lossy(&output.stderr)));
    }
    let rows: Vec<Value> =
        serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))?;
    if rows.len() != requests.len() {
        return Err(failure(3, "incomplete package resolutions"));
    }
    let mut report = json!({"versions":{}});
    for ((name, min), pair) in packages.into_iter().zip(rows.as_chunks::<2>().0) {
        if let Some(version) = installed(name, &pair[0], &pair[1])? {
            record(&mut report, name, &version, min)?;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn core_gates_and_optional_notes_are_distinct() {
        let mut result = json!({"versions":{}});
        for version in ["17.9.0", "18.0", "19.0.0-beta"] {
            assert_eq!(
                record(&mut result, "react", version, Some(18))
                    .expect_err("unsupported")
                    .0,
                4
            );
        }
        record(&mut result, "react", "19.2.0", Some(18)).expect("newer");
        record(&mut result, "next", "15.1.2", None).expect("optional");
        record(&mut result, "zod", "5.0.0-beta", None).expect("preview");
        assert_eq!(result["versionNotes"][0]["package"], "next");
        assert_eq!(
            result["versionNotes"][1]["note"],
            "non-stable version; tested baseline is 4.x+"
        );
        assert_eq!(result["versions"]["react"], "19.2.0");
    }
    #[test]
    fn hidden_manifest_search_requires_matching_name() {
        let temp = tempfile::tempdir().expect("package");
        fs::create_dir(temp.path().join("dist")).expect("dist");
        fs::write(
            temp.path().join("dist/package.json"),
            r#"{"name":"other","version":"9"}"#,
        )
        .expect("other");
        fs::write(
            temp.path().join("package.json"),
            r#"{"name":"lib","version":"1.2.3"}"#,
        )
        .expect("manifest");
        let hidden = json!({"code":"ERR_PACKAGE_PATH_NOT_EXPORTED"});
        let entry = json!({"path":temp.path().join("dist/main.js")});
        assert_eq!(
            installed("lib", &hidden, &entry).expect("find").as_deref(),
            Some("1.2.3")
        );
        assert!(
            installed("lib", &json!({"code":"MODULE_NOT_FOUND"}), &entry)
                .expect("missing")
                .is_none()
        );
    }
}
