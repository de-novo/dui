//! The only Mac-specific step. Keep Swift's resolved symbols and expression locations.
use super::*;
use std::{path::Path, process::Command};

fn prune(node: &mut V) {
    match node {
        V::Array(items) => items.iter_mut().for_each(prune),
        V::Object(fields) => {
            let getter = fields.get("readImpl").is_some_and(|v| v == "getter");
            fields.retain(|k, v| match k.as_str() {
                "filename"
                | "compiler_version"
                | "conformances"
                | "captures"
                | "inherits"
                | "substitutions"
                | "type_usr"
                | "builtin_initializer"
                | "function_ref"
                | "decl_context"
                | "init_context"
                | "isolation_crossing"
                | "interface_type"
                | "implicit"
                | "nothrow"
                | "default_args_owner"
                | "implicit_self_decl"
                | "access" => false,
                "accessors" => getter,
                "type" => v == SHADER,
                _ => true,
            });
            fields.values_mut().for_each(prune)
        }
        _ => {}
    }
}
pub(crate) fn trees(given: &V) -> Result<V, String> {
    let (sdk, target) = match text(&given["platform"]) {
        "macOS" => ("macosx", "arm64-apple-macosx15.0"),
        "iOS" => ("iphoneos", "arm64-apple-ios18.0"),
        other => return Err(format!("unknown Swift platform {other}")),
    };
    let path = Command::new("xcrun")
        .args(["--sdk", sdk, "--show-sdk-path"])
        .output()
        .map_err(|e| e.to_string())?;
    if !path.status.success() {
        return Err(String::from_utf8_lossy(&path.stderr).into_owned());
    }
    let path = String::from_utf8(path.stdout).map_err(|e| e.to_string())?;
    let sources = list(&given["sources"]);
    sources
        .iter()
        .map(|source| {
            let source = text(source);
            let output = Command::new("xcrun")
                .args([
                    "swiftc",
                    "-frontend",
                    "-dump-ast",
                    "-dump-ast-format",
                    "json",
                    "-sdk",
                    path.trim(),
                    "-target",
                    given["target"].as_str().unwrap_or(target),
                    "-module-name",
                    given["module"].as_str().unwrap_or("App"),
                ])
                .args(list(&given["flags"]).iter().map(text))
                .args(["-primary-file", source])
                .args(sources.iter().map(text).filter(|s| *s != source))
                .output()
                .map_err(|e| e.to_string())?;
            if !output.status.success() || output.stdout.len() > 1 << 29 {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let reason = stderr
                    .lines()
                    .find_map(|line| line.find("error: ").map(|i| &line[i..]))
                    .unwrap_or("no tree");
                return Err(format!(
                    "the Swift compiler does not accept {source}: {reason}"
                ));
            }
            let mut tree: V = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
            prune(&mut tree);
            Ok(json!({"file":Path::new(source).file_name().and_then(|s|s.to_str()),"tree":tree}))
        })
        .collect()
}
#[test]
fn compiler_metadata_is_omitted_but_getters_and_shader_types_remain() {
    let mut v = json!({"filename":"a","type":"int","accessors":[{}],"items":[{"type":SHADER,"accessors":[{"implicit":true}],"readImpl":"getter"}]});
    prune(&mut v);
    assert_eq!(
        v,
        json!({"items":[{"type":SHADER,"accessors":[{}],"readImpl":"getter"}]})
    );
    assert!(trees(&json!({"platform":"unknown"})).is_err());
}
