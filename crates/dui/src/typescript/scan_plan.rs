//! Prepare immutable inputs before starting the installed compiler.
use super::*;
use dui_lang_typescript::discovery::{DiscoveryOptions, discover_typescript_compiler, evidence};
use std::collections::{BTreeMap, BTreeSet};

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

fn queries(spec: &Value) -> Value {
    let Some(rows) = spec["typeQueries"].as_array() else {
        return Value::Null;
    };
    let mut groups = BTreeMap::new();
    for row in rows {
        if let Some(file) = row["file"].as_str()
            && row["id"].is_string()
            && row["start"].is_number()
            && row["end"].is_number()
        {
            groups.entry(file).or_insert_with(Vec::new).push(row);
        }
    }
    // Array.sort on the old [file, queries] pairs compared their JS strings.
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_cached_key(|(file, rows)| {
        format!("{file},{}", vec!["[object Object]"; rows.len()].join(","))
            .encode_utf16()
            .collect::<Vec<_>>()
    });
    json!(groups)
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
    let symbols: Vec<_> = rules
        .iter()
        .filter(|r| r["kind"] == "control")
        .map(|r| &r["symbol"])
        .collect();
    report["queries"] = queries(&spec);
    report["configs"] = Value::Array(
        scopes
            .iter()
            .map(|s| Value::from(s["tsconfig"].as_str().unwrap_or("tsconfig.json")))
            .collect(),
    );
    report["scopes"] = Value::Array(scopes);
    let plan = json!({
        "primitiveAdapter":{"symbol":"usePrimitive","path":"/node_modules/@ui-sdk/react/"},
        "controlSymbols":symbols,
        "shapeLimits":{"depth":3,"objectDepth":4,"fields":64},
        "response":{"budget":180,"depth":9,"fields":48,"path":r"^/(?!/)(?![\s\S]*[\\#])"},
        "fieldLimit":32, "fieldRules":["store","machine","form","search"],
        "configs":report["configs"], "queries":report["queries"].is_array(), "rules":rules,
        "literalKinds":super::controls::LITERALS, "attributes":super::controls::attributes(), "compiler":dui_lang_typescript::discovery::loader(&discovery)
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
    #[test]
    fn query_groups_keep_duplicates_and_filter_missing_ranges() {
        let a = json!({"id":"a","file":"a","start":0,"end":2});
        let b = json!({"id":"b","file":"b","start":4,"end":7});
        assert_eq!(
            queries(&json!({"typeQueries":[b,a,{},a]})),
            json!([["a", [a, a]], ["b", [b]]])
        );
        assert!(queries(&json!({})).is_null());
    }
}
