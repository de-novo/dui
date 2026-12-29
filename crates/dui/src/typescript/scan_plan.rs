//! Prepare immutable inputs before starting the installed compiler.
use super::*;
use dui_lang_typescript::discovery::{DiscoveryOptions, discover_typescript_compiler, evidence};
use std::collections::BTreeSet;

fn read(path: &Path) -> Reply {
    let bytes = fs::read(path).map_err(|e| failure(3, &format!("{}: {e}", path.display())))?;
    serde_json::from_slice(&bytes).map_err(|e| failure(3, &e.to_string()))
}

fn rules(spec: &Value, path: &Path) -> Result<Vec<Value>, (u8, Value)> {
    let mut packs = Vec::new();
    for (name, text) in [
        ("web.json", include_str!("../../../../rules/web.json")),
        ("ui-sdk.json", include_str!("../../../../rules/ui-sdk.json")),
    ] {
        packs.push((
            name.to_owned(),
            serde_json::from_str::<Value>(text).map_err(|e| failure(3, &e.to_string()))?,
        ));
    }
    if !spec["rulePacks"].is_null() {
        let paths = spec["rulePacks"]
            .as_array()
            .ok_or_else(|| failure(3, "invalid rulePacks"))?;
        for entry in paths {
            let file = path.parent().unwrap_or(Path::new(".")).join(
                entry
                    .as_str()
                    .ok_or_else(|| failure(3, "invalid rule pack path"))?,
            );
            packs.push((file.display().to_string(), read(&file)?));
        }
    }
    let mut rules = Vec::new();
    for (name, mut pack) in packs {
        if pack["schemaVersion"] != 1
            || pack.as_object().is_none_or(|row| row.len() != 2)
            || !pack["rules"].is_array()
        {
            return Err(failure(3, &format!("unsupported rule pack: {name}")));
        }
        if let Value::Array(rows) = pack["rules"].take() {
            rules.extend(rows);
        }
    }
    validate(&rules)?;
    Ok(rules)
}

fn validate(rows: &[Value]) -> Result<(), (u8, Value)> {
    let mut seen = BTreeSet::new();
    for row in rows {
        let package = row["package"].as_str().unwrap_or_default();
        let symbol = row["symbol"].as_str().unwrap_or_default();
        if package.is_empty()
            || symbol.is_empty()
            || !matches!(
                row["kind"].as_str(),
                Some(
                    "slot"
                        | "store"
                        | "machine"
                        | "form"
                        | "route"
                        | "query"
                        | "schema"
                        | "search"
                        | "control"
                        | "primitive"
                )
            )
            || row.as_object().is_none_or(|row| row.len() != 3)
            || !seen.insert((package, symbol))
        {
            return Err(failure(
                3,
                &format!("invalid rule: {}", json!([row["package"], row["symbol"]])),
            ));
        }
    }
    Ok(())
}

pub(super) fn prepare(root: &Path, path: &Path, dir: &Path) -> Reply {
    let spec = read(path)?;
    let mut rules = rules(&spec, path)?;
    let app = root.join(spec["appRoot"].as_str().unwrap_or("."));
    let discovery = discover_typescript_compiler(
        root,
        DiscoveryOptions {
            allow_typescript6: true,
            dependency_roots: &[&app, root],
        },
    )
    .map_err(|e| failure(3, &e.to_string()))?;
    if discovery["status"] != "selected" {
        return Err((
            4,
            json!({"status":"unsupported","reason":discovery["reason"]}),
        ));
    }
    let mut report = super::versions::inspect(&app, spec["host"] == "next", &rules, dir)?;
    report["compilerProvenance"] = discovery["compilerProvenance"].clone();
    report["compilerDiscovery"] = evidence(&discovery, false);
    let mut scopes = vec![&spec];
    if let Some(additional) = spec["additionalScopes"].as_array() {
        scopes.extend(additional);
    }
    let scopes: Vec<_> = scopes
        .into_iter()
        .map(|row| {
            json!({
                "tsconfig": row["tsconfig"],
                "sources": row["sources"],
                "sourceDirs": row["sourceDirs"],
            })
        })
        .collect();
    report["controlRules"] = Value::Array(
        rules
            .iter()
            .filter(|row| row["kind"] == "control")
            .cloned()
            .collect(),
    );
    for rule in &mut rules {
        let package = rule["package"].as_str().expect("validated package");
        let paths = json!([
            format!("/node_modules/{package}/"),
            format!("/node_modules/@types/{package}/")
        ]);
        rule["paths"] = paths;
    }
    report["primitiveRules"] = Value::Array(
        rules
            .iter()
            .filter(|row| row["kind"] == "primitive")
            .cloned()
            .collect(),
    );
    report["rules"] = Value::Array(rules);
    report["scopes"] = Value::Array(scopes);
    let plan = json!({
        "compiler":dui_lang_typescript::discovery::loader(&discovery),
        "fields":super::host::FIELDS,
    });
    fs::write(dir.join("plan.json"), plan.to_string()).map_err(|e| failure(3, &e.to_string()))?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_combined_packs_before_loading_compiler() {
        let rule = json!({"package":"react","symbol":"useState","kind":"slot"});
        let mut rows = rules(&json!({}), Path::new("spec.json")).expect("built-ins");
        rows.push(rule.clone());
        assert_eq!(
            validate(&rows).expect_err("duplicate").1["reason"],
            r#"invalid rule: ["react","useState"]"#
        );
        for invalid in [
            json!({"kind":"other", "package":"x","symbol":"y"}),
            json!({"kind":"slot","symbol":"x","package":"y","extra":true}),
            Value::Null,
        ] {
            assert!(validate(&[invalid]).is_err());
        }
    }
}
