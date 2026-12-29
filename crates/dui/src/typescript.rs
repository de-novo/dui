mod compiler_check;
mod controls;
mod facts;
mod primitives;
mod queries;
mod scan_plan;
mod versions;

pub(crate) use compiler_check::{scan, write_vite_selection};

use crate::{Reply, failure, ports::TypeOracle};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

pub(crate) fn parse_node_major(version_stdout: &str) -> Option<u32> {
    let trimmed = version_stdout.trim().strip_prefix('v')?;
    trimmed.split('.').next()?.parse::<u32>().ok()
}

pub(crate) fn is_supported_node_version(version_stdout: &str) -> bool {
    parse_node_major(version_stdout).is_some_and(|major| major >= 22)
}

pub struct TypeScript;
impl TypeOracle for TypeScript {
    fn facts(&self, project: &Path, spec: &Path) -> Reply {
        scan(project)?;
        let temp = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
        let adapter_dir = temp.path().join("typescript");
        fs::create_dir_all(&adapter_dir).map_err(|e| failure(3, &e.to_string()))?;
        let script = adapter_dir.join("facts.mjs");
        fs::write(
            &script,
            include_str!(concat!(env!("OUT_DIR"), "/typescript/facts.mjs")),
        )
        .and_then(|_| {
            fs::write(
                temp.path().join("typescript-compiler-discovery.mjs"),
                include_str!(concat!(
                    env!("OUT_DIR"),
                    "/typescript-compiler-discovery.mjs"
                )),
            )
        })
        .map_err(|e| failure(3, &e.to_string()))?;
        let version = Command::new("node")
            .arg("--version")
            .output()
            .map_err(|_| failure(4, "Node 22+ required"))?;
        let version_str = String::from_utf8_lossy(&version.stdout);
        if !is_supported_node_version(&version_str) {
            return Err((
                4,
                json!({"status":"unsupported","reason":"Node 22+ required"}),
            ));
        }
        let root = project
            .canonicalize()
            .map_err(|_| failure(2, "invalid project"))?;
        let report = scan_plan::prepare(&root, spec, temp.path())?;
        let mut command = Command::new("node");
        command
            .arg(script)
            .arg(root)
            .arg(temp.path().join("plan.json"));
        if report["queries"].is_array() {
            let mut result = queries::run(&mut command, &report, temp.path())?;
            facts::assemble(&mut result, report)?;
            return Ok(result);
        }
        let output = command.output().map_err(|e| failure(3, &e.to_string()))?;
        if output.status.code() == Some(4) {
            let unsupported =
                serde_json::from_slice(&output.stderr).map_err(|e| failure(3, &e.to_string()))?;
            return Err((4, unsupported));
        }
        if !output.status.success() {
            return Err(failure(3, &String::from_utf8_lossy(&output.stderr)));
        }
        let mut result: Value =
            serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))?;
        facts::assemble(&mut result, report)?;
        if result.get("inputTypes").is_some() {
            return Ok(result);
        }
        if let Some(facts) = result["facts"].as_array_mut() {
            for f in facts.iter_mut().filter(|f| f["kind"] != "httpResponse") {
                if !f["shape"].is_null() {
                    f["representatives"] = json!(dui_core::discovery::representatives(&f["shape"]));
                }
            }
        }
        result["autoMocks"] = dui_core::mock::responses(
            result["facts"]
                .as_array()
                .ok_or_else(|| failure(3, "missing facts"))?,
        );
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_node_22_24_26_and_rejects_older_majors() {
        assert!(is_supported_node_version("v22.22.0\n"));
        assert!(is_supported_node_version("v24.10.1\n"));
        assert!(is_supported_node_version("v26.8.1\n"));
        assert!(!is_supported_node_version("v20.18.0\n"));
        assert!(!is_supported_node_version("v18.19.0\n"));
        assert!(!is_supported_node_version(""));
    }
}

#[cfg(test)]
mod compiler_controls {
    use super::*;

    #[test]
    fn installed_compiler_supplies_control_spans_and_primitive_presence() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
        {
            return;
        }
        let temp = tempfile::tempdir_in(&workspace).expect("fixture");
        let root = temp.path();
        let sdk = root.join("node_modules/@ui-sdk/core");
        fs::create_dir_all(&sdk).expect("package");
        fs::write(
            sdk.join("package.json"),
            r#"{"name":"@ui-sdk/core","version":"1.0.0","types":"index.d.ts"}"#,
        )
        .expect("manifest");
        fs::write(
            sdk.join("index.d.ts"),
            "export declare function definePrimitive(input: unknown): any;",
        )
        .expect("declaration");
        fs::write(
            root.join("tsconfig.json"),
            r#"{"compilerOptions":{"jsx":"preserve","strict":true},"files":["view.tsx"]}"#,
        )
        .expect("config");
        let source = r#"import { definePrimitive } from "@ui-sdk/core";
declare function slot(o: unknown): any;
const menu = definePrimitive({
  name: "Menu",
  state: (opts: {open:boolean}) => ({visible:opts.open}),
  slots: () => ({
    Body: slot({present:(s:{visible:boolean}) => !s.visible}),
    Alt: slot({present:(s:{visible:boolean}) => false === s.visible}),
    Bad: slot({present:false})
  })
});
export function App({ready}:{ready:boolean}) {
  return <div><dialog role="dialog" open={ready}/><details open={(true)}/></div>;
}"#;
        fs::write(root.join("view.tsx"), source).expect("source");
        let spec = root.join("spec.json");
        fs::write(&spec, "{}").expect("spec");
        let result = TypeScript.facts(root, &spec).expect("official compiler");
        let rows = result["facts"].as_array().expect("facts");
        let find = |kind: &str| {
            rows.iter()
                .find(|row| row["kind"] == kind)
                .expect("expected fact")
        };
        assert_eq!(find("control")["ariaRole"], "dialog");
        assert_eq!(
            rows.iter().filter(|row| row["kind"] == "control").count(),
            1
        );
        let offset = source.rfind("ready").expect("attribute");
        assert_eq!(find("overlay")["expr"], json!([offset, offset + 5]));
        let slots = &find("primitive")["slots"];
        assert_eq!(slots[0]["present"]["predicate"]["operator"], "falsy");
        assert_eq!(slots[1]["present"]["predicate"]["value"], false);
        assert_eq!(slots[2]["present"]["status"], "unresolved");
    }
}
