//! Owns proving that a project has an official stable TypeScript compiler.

use crate::ports::{Reply, failure};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

// Run the shared JavaScript compiler discovery so `check-ts` and every adapter
// resolve the project's official TypeScript compiler through one implementation.
fn discover_project_typescript_compiler(root: &Path) -> Result<Value, (u8, Value)> {
    let unsupported = |reason: &str| (4, json!({"status":"unsupported","reason":reason}));
    let temp = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
    fs::write(
        temp.path().join("typescript-compiler-discovery.mjs"),
        include_str!("../../../../adapters/typescript-compiler-discovery.mjs"),
    )
    .and_then(|_| {
        fs::write(
            temp.path().join("discover-typescript-compiler.mjs"),
            include_str!("../../../../adapters/discover-typescript-compiler.mjs"),
        )
    })
    .map_err(|e| failure(3, &e.to_string()))?;
    let output = Command::new("node")
        .arg(temp.path().join("discover-typescript-compiler.mjs"))
        .arg(root)
        .arg("--allow-typescript6")
        .output()
        .map_err(|_| unsupported("Node 22+ required for TypeScript compiler discovery"))?;
    if !output.status.success() {
        return Err(unsupported(
            "Node 22+ required for TypeScript compiler discovery",
        ));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|e| failure(3, &format!("invalid compiler discovery result: {e}")))
}

pub(crate) fn scan(root: &Path) -> Reply {
    if !root.is_dir() {
        return Err(failure(2, "project directory does not exist"));
    }
    let root = root
        .canonicalize()
        .map_err(|_| failure(3, "cannot resolve project"))?;
    let discovery = discover_project_typescript_compiler(&root)?;
    let unsupported = |reason: &str| (4, json!({"status":"unsupported","reason":reason}));
    let compiler = match discovery["status"].as_str() {
        Some("selected") => discovery["compiler"].clone(),
        Some("ambiguous") => {
            return Err(unsupported(discovery["reason"].as_str().unwrap_or(
                "project has multiple official stable TypeScript 7.x compiler candidates",
            )));
        }
        _ => {
            return Err(unsupported(discovery["reason"].as_str().unwrap_or(
                "project requires official stable TypeScript 6.x or 7.x",
            )));
        }
    };
    let package = compiler["directory"]
        .as_str()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| unsupported("typescript package unavailable"))?;
    let metadata = compiler["manifest"].clone();
    if metadata.is_null() {
        return Err(unsupported("typescript package unavailable"));
    }
    let official_alias = metadata["name"] == "@typescript/typescript6"
        && metadata["version"]
            .as_str()
            .is_some_and(|v| v.starts_with("6."));
    if metadata["name"] != "typescript" && !official_alias {
        return Err(unsupported("unrecognized compiler package"));
    }
    let bin = metadata
        .pointer(if official_alias {
            "/bin/tsc6"
        } else {
            "/bin/tsc"
        })
        .and_then(Value::as_str)
        .ok_or_else(|| unsupported("tsc missing"))?;
    let bin = package
        .join(bin)
        .canonicalize()
        .map_err(|_| unsupported("tsc unavailable"))?;
    if !bin.starts_with(
        package
            .canonicalize()
            .map_err(|_| failure(3, "cannot resolve compiler package"))?,
    ) {
        return Err(unsupported("unexpected compiler entry point"));
    }
    let output = Command::new(bin)
        .arg("--version")
        .current_dir(root)
        .output()
        .map_err(|_| unsupported("tsc unavailable"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let version = stdout.trim().strip_prefix("Version ").unwrap_or("");
    // The official TS6 wrapper has its own version and delegates to the project's
    // resolved TypeScript 6 compiler. Compare the CLI with that compiler's API.
    let matches_install = if official_alias {
        let api = Command::new("node")
            .args([
                "--input-type=module",
                "--eval",
                include_str!(concat!(env!("OUT_DIR"), "/typescript/version.mjs")),
            ])
            .arg(&package)
            .output()
            .map_err(|_| unsupported("compiler API unavailable"))?;
        api.status.success()
            && version.starts_with("6.")
            && String::from_utf8_lossy(&api.stdout).trim() == version
    } else {
        metadata["version"] == version
    };
    if !output.status.success() || !matches_install || !is_supported_ts(version) {
        return Err((
            4,
            json!({"status":"unsupported","reason":"project requires official stable TypeScript 6.x or 7.x","observed":version}),
        ));
    }
    let mut result = json!({"status":"ok","checked":"typescript","version":version});
    if compiler["provenance"].is_object() {
        result["compilerProvenance"] = compiler["provenance"].clone();
    }
    Ok(result)
}

fn is_supported_ts(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 3
        && matches!(parts[0], "6" | "7")
        && parts[1..].iter().all(|s| {
            !s.is_empty()
                && (s.len() == 1 || !s.starts_with('0'))
                && s.bytes().all(|c| c.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::is_supported_ts;

    #[test]
    fn accepts_only_stable_six_and_seven() {
        for version in ["6.0.2", "6.0.3", "7.0.2"] {
            assert!(is_supported_ts(version));
        }
        for version in [
            "5.9.3",
            "8.0.0",
            "6.0.0-beta",
            "7.1.0-rc.1",
            "6.00.1",
            "6.0",
        ] {
            assert!(!is_supported_ts(version), "{version}");
        }
    }
}
