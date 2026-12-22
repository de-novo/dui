//! Owns reading what the compiler answered about slot types.

use dui_core::{source_model::SourceModel, state_domain::FiniteDomain};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub(super) fn compiler_shapes(
    oracle: Option<&Value>,
) -> BTreeMap<String, (String, Value, bool, bool)> {
    let mut out = BTreeMap::new();
    if let Some(value) = oracle
        .and_then(|v| v.get("inputTypes"))
        .and_then(Value::as_array)
    {
        for row in value {
            let Some(id) = row.get("id").and_then(Value::as_str) else {
                continue;
            };
            let ty = row
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned();
            let shape = row
                .get("shape")
                .cloned()
                .unwrap_or_else(|| json!({"kind":"unknown"}));
            let checked = row.get("evidence").and_then(Value::as_str) != Some("unavailable");
            // The pre-overlay input oracle only matched identifier nodes. The semantic overlay
            // deliberately accepts other expression kinds, but states made representable only by
            // that richer evidence are lower priority than the existing review states.
            let legacy = row
                .get("targetIdentifier")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            out.insert(id.to_owned(), (ty, shape, checked, legacy));
        }
    }
    out
}

/// A checked type bounds a single slot. It does not establish a default,
/// the activation of a branch, or independence from any other slot.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CompilerStateDomain<'a> {
    slot_id: &'a str,
    location: &'a dui_core::source_model::Location,
    compiler: &'a str,
    #[serde(rename = "type")]
    type_name: &'a str,
    values: FiniteDomain,
    evidence: &'static str,
}

pub(crate) fn compiler_state_domains<'a>(
    model: &'a SourceModel,
    oracle: Option<&'a Value>,
    source_root: &Path,
) -> Vec<CompilerStateDomain<'a>> {
    let Some(answer) = oracle.filter(|answer| answer["status"] == "ok") else {
        return Vec::new();
    };
    let Some(compiler) = answer["compiler"].as_str().filter(|s| !s.trim().is_empty()) else {
        return Vec::new();
    };
    // Never resolve a repeated ID by whichever response happened to arrive last.
    let mut rows = BTreeMap::new();
    for row in answer["inputTypes"].as_array().into_iter().flatten() {
        if let Some(id) = row["id"].as_str() {
            rows.entry(id)
                .and_modify(|previous| *previous = None)
                .or_insert(Some(row));
        }
    }
    let mut domains = Vec::new();
    for slot in model.components.iter().flat_map(|c| &c.slots) {
        let Some(Some(row)) = rows.get(slot.id.as_str()) else {
            continue;
        };
        let loc = &slot.location;
        if row["evidence"] != "checked"
            || row["name"] != slot.name
            || row["slotKind"] != json!(slot.kind)
            || row["start"] != loc.start
            || row["end"] != loc.end
            || row["file"]
                != source_root
                    .join(&loc.file)
                    .to_string_lossy()
                    .replace('\\', "/")
        {
            continue;
        }
        let Some(type_name) = row["type"].as_str().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        if let Some(values) = FiniteDomain::from_shape(&row["shape"]) {
            domains.push(CompilerStateDomain {
                slot_id: &slot.id,
                location: loc,
                compiler,
                type_name,
                values,
                evidence: "compiler-candidate",
            });
        }
    }
    domains.sort_by_key(|domain| domain.slot_id);
    domains
}

#[cfg(test)]
mod tests {
    use super::compiler_state_domains;
    use serde_json::{Value, json};
    use std::{fs, path::Path};

    #[test]
    fn compiler_candidates_require_unique_checked_evidence_at_the_mapped_slot() {
        let dir = tempfile::tempdir().expect("project");
        fs::write(
            dir.path().join("App.tsx"),
            r#"
export default function Panel({locale, open}: {locale: "ko" | "en"; open: boolean}) {
  return <main lang={locale} hidden={!open} />;
}
"#,
        )
        .expect("source");
        let model = dui_lang_typescript::extract(dir.path(), Path::new("App.tsx")).expect("model");
        let mut queries = crate::tsx_map::semantic_queries(&model, dir.path());
        queries.retain(|q| matches!(q["name"].as_str(), Some("locale" | "open")));
        assert_eq!(queries.len(), 2);
        for row in &mut queries {
            row["evidence"] = json!("checked");
            if row["name"] == "locale" {
                row["type"] = json!("Locale");
                row["shape"] = json!({"kind":"union","members":[{"kind":"literal","value":"ko"},{"kind":"literal","value":"en"}]});
            } else {
                row["type"] = json!("boolean");
                row["shape"] = json!({"kind":"boolean"});
            }
        }
        let mut oracle = json!({"status":"ok","compiler":"7.0.0","inputTypes":queries});
        let project =
            |oracle: &Value| json!(compiler_state_domains(&model, Some(oracle), dir.path()));
        let domains = project(&oracle);
        assert_eq!(domains[0]["values"], json!(["en", "ko"]));
        assert_eq!(domains[0]["compiler"], "7.0.0");
        assert_eq!(domains[0]["type"], "Locale");
        assert_eq!(domains[0]["location"]["file"], "App.tsx");
        assert_eq!(domains[0]["evidence"], "compiler-candidate");
        assert_eq!(domains[1]["values"], json!([false, true]));
        assert_eq!(domains.as_array().expect("domains").len(), 2);
        oracle["inputTypes"]
            .as_array_mut()
            .expect("queries")
            .reverse();
        assert_eq!(domains, project(&oracle));
        assert!(compiler_state_domains(&model, None, dir.path()).is_empty());
        assert!(
            compiler_state_domains(&model, Some(&oracle), &dir.path().join("other")).is_empty()
        );
        for (key, bad) in [("status", json!("error")), ("compiler", Value::Null)] {
            let mut incomplete = oracle.clone();
            incomplete[key] = bad;
            assert_eq!(project(&incomplete), json!([]));
        }
        for (key, bad) in [
            ("evidence", json!("unavailable")),
            ("evidence", Value::Null),
            ("name", json!("other")),
            ("start", json!(999)),
            ("slotKind", json!("local")),
            ("type", Value::Null),
            ("shape", json!({"kind":"string"})),
        ] {
            let mut incomplete = oracle.clone();
            incomplete["inputTypes"][0][key] = bad;
            assert_eq!(
                project(&incomplete).as_array().expect("domains").len(),
                1,
                "{key}"
            );
        }
        let repeat = oracle["inputTypes"][0].clone();
        oracle["inputTypes"]
            .as_array_mut()
            .expect("queries")
            .push(repeat);
        assert_eq!(project(&oracle).as_array().expect("domains").len(), 1);
    }
}
