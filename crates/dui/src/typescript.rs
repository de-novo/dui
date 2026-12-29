mod compiler_check;
mod facts;
mod scan_plan;
mod versions;

pub(crate) use compiler_check::scan;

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
        let output = Command::new("node")
            .arg(script)
            .arg(root)
            .arg(temp.path().join("plan.json"))
            .output()
            .map_err(|e| failure(3, &e.to_string()))?;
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
