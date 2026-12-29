//! Select files from the official program before traversing any compiler nodes.
use super::*;

fn names(value: &Value) -> Result<Vec<&str>, (u8, Value)> {
    if value.is_null() {
        return Ok(Vec::new());
    }
    value
        .as_array()
        .ok_or_else(|| failure(3, "expected a source list"))?
        .iter()
        .map(|s| {
            s.as_str()
                .ok_or_else(|| failure(3, "expected a source path"))
        })
        .collect()
}

fn normalize(path: &str) -> String {
    path.replace(std::path::MAIN_SEPARATOR, "/")
}

pub(super) fn select(scope: &Value, observed: &Value, graph: &mut Value) -> Reply {
    let dirs = names(&scope["sourceDirs"])?;
    let mut files = names(&scope["sources"])?;
    let implicit = scope["sources"].is_null() && dirs.is_empty();
    for row in observed
        .as_array()
        .ok_or_else(|| failure(3, "missing compiler roots"))?
    {
        let path = row[0]
            .as_str()
            .ok_or_else(|| failure(3, "invalid compiler path"))?;
        if path.contains("/node_modules/") || path.ends_with(".d.ts") {
            continue;
        }
        let file = row[1]
            .as_str()
            .ok_or_else(|| failure(3, "invalid relative path"))?;
        if implicit
            || dirs.iter().any(|dir| {
                file.strip_prefix(dir)
                    .is_some_and(|rest| rest.starts_with('/'))
            })
        {
            files.push(file);
        }
    }
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    files.dedup();
    for file in &files {
        graph[normalize(file)] = json!([]);
    }
    Ok(json!(files))
}

pub(super) fn attach(result: &mut Value, mut graph: Value) -> Result<(), (u8, Value)> {
    let Some(Value::Array(edges)) = result
        .as_object_mut()
        .and_then(|obj| obj.remove("dependencies"))
    else {
        return Err(failure(3, "missing compiler dependencies"));
    };
    for edge in edges {
        let [source, absolute, target] = edge.as_array().map(Vec::as_slice).unwrap_or_default()
        else {
            return Err(failure(3, "invalid dependency"));
        };
        let source = normalize(source.as_str().unwrap_or_default());
        let target = normalize(target.as_str().unwrap_or_default());
        if absolute
            .as_str()
            .is_none_or(|s| s.contains("/node_modules/"))
            || target.is_empty()
            || target == source
            || target == ".."
            || target.starts_with("../")
        {
            continue;
        }
        let deps = graph[&source]
            .as_array_mut()
            .ok_or_else(|| failure(3, "dependency source outside selection"))?;
        deps.push(target.into());
    }
    result["moduleGraph"] = graph;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_sources_union_with_directories_before_graph_filtering() {
        let roots = json!([
            ["/app/src/z.ts", "src/z.ts"],
            ["/app/src/a.d.ts", "src/a.d.ts"],
            ["/app/src2/a.ts", "src2/a.ts"],
            ["/app/node_modules/b.ts", "node_modules/b.ts"]
        ]);
        let mut graph = json!({});
        assert_eq!(
            select(
                &json!({"sources":["b.ts","b.ts"],"sourceDirs":["src"]}),
                &roots,
                &mut graph
            )
            .expect("selection"),
            json!(["b.ts", "src/z.ts"])
        );
        let mut result = json!({"dependencies":[["b.ts","/app/src/z.ts","src/z.ts"],["b.ts","/app/b.ts","b.ts"],["b.ts","/app/node_modules/a.ts","node_modules/a.ts"],["b.ts","/other.ts","../other.ts"]]});
        attach(&mut result, graph).expect("graph");
        assert_eq!(
            result,
            json!({"moduleGraph":{"b.ts":["src/z.ts"],"src/z.ts":[]}})
        );
    }
    #[test]
    fn omitted_sources_are_distinct_from_empty_sources() {
        let roots = json!([["/x.ts", "x.ts"]]);
        assert_eq!(
            select(&json!({}), &roots, &mut json!({})).expect("implicit"),
            json!(["x.ts"])
        );
        assert_eq!(
            select(&json!({"sources":[]}), &roots, &mut json!({})).expect("explicit"),
            json!([])
        );
    }
}
