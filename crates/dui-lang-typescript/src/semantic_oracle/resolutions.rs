//! Preserve the first compiler answer at the strongest available resolution.
use dui_ports::CompilerModuleResolution as Resolution;
use serde_json::Value;
use std::collections::BTreeMap;

fn classify(row: &Value) -> Option<Resolution> {
    Some(match row.get("status")?.as_str()? {
        "file" => {
            let path = row.get("path")?.as_str()?;
            let is_declaration = row["isDeclaration"].as_bool().unwrap_or_else(|| {
                let path = path.to_ascii_lowercase();
                [".d.ts", ".d.cts", ".d.mts"]
                    .iter()
                    .any(|extension| path.ends_with(extension))
            });
            let is_external_library = row["isExternalLibrary"].as_bool().unwrap_or_else(|| {
                path.contains("/node_modules/") || path.contains("\\node_modules\\")
            });
            Resolution::File {
                path: path.into(),
                is_declaration,
                is_external_library,
            }
        }
        "ambient" => Resolution::Ambient,
        "unresolved" => Resolution::Unresolved {
            matches_paths: row["matchesPaths"] == true,
        },
        _ => return None,
    })
}

fn priority(value: &Resolution) -> u8 {
    match value {
        Resolution::File { .. } => 3,
        Resolution::Ambient => 2,
        Resolution::Unresolved { .. } => 1,
    }
}

pub(super) fn collect(value: &Value) -> BTreeMap<String, Resolution> {
    let mut results = BTreeMap::new();
    for row in value.as_array().into_iter().flatten() {
        let Some(specifier) = row["specifier"].as_str().filter(|name| !name.is_empty()) else {
            continue;
        };
        let Some(answer) = classify(row) else {
            continue;
        };
        if results
            .get(specifier)
            .is_none_or(|prev| priority(prev) < priority(&answer))
        {
            results.insert(specifier.to_owned(), answer);
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn first_file_wins_over_ambient_and_unresolved_and_metadata_wins_over_suffixes() {
        let rows = collect(&json!([
            {"specifier":"a","status":"unresolved","matchesPaths":false},
            {"specifier":"a","status":"ambient"},
            {"specifier":"a","status":"file","path":"/node_modules/a/x.d.mTs"},
            {"specifier":"a","status":"file","path":"second.ts"},
            {"specifier":"a","status":"ambient"},
            {"specifier":"a","status":"unresolved","matchesPaths":false},
            {"specifier":"b","status":"unresolved","matchesPaths":false},
            {"specifier":"b","status":"ambient"},
            {"specifier":"@app/x","status":"unresolved","matchesPaths":true},
            {"specifier":"c","status":"file","path":r"C:\node_modules\a\x.d.cts"},
            {"specifier":"d","status":"file","path":"/node_modules/a/override.d.ts","isDeclaration":false,"isExternalLibrary":false}
        ]));
        assert_eq!(rows.len(), 5);
        assert_eq!(
            rows["a"],
            Resolution::File {
                path: "/node_modules/a/x.d.mTs".into(),
                is_declaration: true,
                is_external_library: true
            }
        );
        assert_eq!(rows["b"], Resolution::Ambient);
        assert_eq!(
            rows["@app/x"],
            Resolution::Unresolved {
                matches_paths: true
            }
        );
        assert_eq!(
            rows["c"],
            Resolution::File {
                path: r"C:\node_modules\a\x.d.cts".into(),
                is_declaration: true,
                is_external_library: true
            }
        );
        assert_eq!(
            rows["d"],
            Resolution::File {
                path: "/node_modules/a/override.d.ts".into(),
                is_declaration: false,
                is_external_library: false
            }
        );
    }
}
