//! Select the built server interface and declared resource answers before
//! starting Node. Keep live exports, regular expressions and streams in Node.
use super::ecma::text;
use serde_json::{Value, json};
use std::{borrow::Cow, collections::BTreeMap};

fn enabled(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Null => false,
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// The properties that lead to an export. The default export has none.
fn export_path(name: &str) -> Vec<&str> {
    if matches!(name, "" | "default") {
        Vec::new()
    } else {
        name.split('.').collect()
    }
}

/// Folders below the build, without the slashes around them.
fn asset_roots(declared: &Value) -> Vec<String> {
    let Some(roots) = declared.as_array() else {
        return vec![String::new()];
    };
    let words = roots.iter().map(|root| {
        if root.is_null() {
            String::new()
        } else {
            text(root)
        }
    });
    words
        .map(|root| root.trim_matches('/').to_owned())
        .collect()
}

fn contract(input: &Value) -> Option<Value> {
    let export = export_path(input["export"].as_str()?);
    let construct = match input["construct"].as_str() {
        Some(kind @ ("direct" | "factory" | "class")) => Some(kind),
        _ => None,
    };
    let invoke = &input["invoke"];
    let manifest = &input["manifest"];
    Some(json!({
        "export": export,
        "construct": construct,
        "initialize": enabled(&input["initialize"]),
        "assetReader": enabled(&input["assetReader"]),
        "assetRoots": asset_roots(&input["assetRoots"]),
        "manifest": (manifest.is_object() || manifest.is_array()).then(|| json!({
            "module": manifest["module"],
            "export": export_path(manifest["export"].as_str().unwrap_or_default()),
        })),
        "node": invoke == "node",
        "invoke": if invoke.is_null() { "respond".into() } else { text(invoke) },
    }))
}

// Retain unanswered keys. An explicit null for an absolute URL shadows a
// pathname answer. Borrow bodies so large declared responses are never cloned.
type Answer<'a> = (&'static str, &'a Value, String);
fn answer(value: &Value) -> Answer<'_> {
    let outcome = if value.get("body").is_some() {
        "answered"
    } else if value == "failed" {
        "failed"
    } else {
        "pending"
    };
    let declared = &value["contentType"];
    let kind = if declared.is_null() {
        "application/json".into()
    } else {
        text(declared)
    };
    (outcome, &value["body"], kind)
}

fn resources(state: &Value) -> BTreeMap<Cow<'_, str>, Answer<'_>> {
    let environment = &state["environment"]["resources"];
    let selected = if environment.is_null() {
        &state["resources"]
    } else {
        environment
    };
    match selected {
        Value::Object(items) => items
            .iter()
            .map(|(key, value)| (Cow::Borrowed(key.as_str()), answer(value)))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (Cow::Owned(index.to_string()), answer(value)))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => BTreeMap::new(),
    }
}

/// Modules that reach other processes, threads or machines.
const BLOCKED: [&str; 10] = [
    "net",
    "tls",
    "http",
    "https",
    "http2",
    "dns",
    "dns/promises",
    "child_process",
    "worker_threads",
    "dgram",
];

/// The operations of `node:fs` that the host checks before they run. Opening a
/// file depends on its flags, and asking whether one exists denies nothing.
fn filesystem() -> Value {
    json!({
        "read": ["readFileSync", "readdirSync", "statSync", "lstatSync", "realpathSync", "createReadStream", "accessSync", "opendirSync"],
        "write": [
            "writeFileSync", "appendFileSync", "mkdirSync", "rmSync", "renameSync", "copyFileSync", "cpSync", "unlinkSync",
            "symlinkSync", "linkSync", "chmodSync", "chownSync", "utimesSync", "truncateSync", "createWriteStream",
        ],
        "promises": {
            "read": ["readFile", "readdir", "stat", "lstat", "realpath", "access", "open"],
            "write": [
                "writeFile", "appendFile", "mkdir", "rm", "rename", "copyFile", "cp", "unlink", "symlink", "link", "chmod",
                "chown", "utimes", "truncate",
            ],
        },
    })
}

pub(super) fn encode(state: &Value, request: Value) -> serde_json::Result<Vec<u8>> {
    let settings = json!({
        "contract": contract(&state["serverContract"]),
        "workingDirectory": enabled(&state["serverWorkingDirectory"]).then(|| text(&state["serverWorkingDirectory"])),
        "readRoots": state["serverReadRoots"].as_array().map(|roots| roots.iter().map(text).collect::<Vec<_>>()),
        "env": state["serverEnv"],
    "blocked": BLOCKED.iter().flat_map(|name| [(*name).to_owned(), format!("node:{name}")]).collect::<Vec<_>>(),
        "filesystem": filesystem(),
    });
    serde_json::to_vec(&(settings, request, resources(state)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_resource_table_falls_back_to_the_state() {
        let mut state = json!({"resources":[{"body":"value"},"failed",null]});
        let answers = resources(&state);
        assert_eq!(answers["0"].0, "answered");
        assert_eq!(answers["1"].0, "failed");
        assert_eq!(answers["2"].0, "pending");
        state["environment"] = json!({"resources":{}});
        assert!(resources(&state).is_empty());
    }

    #[test]
    fn an_unknown_constructor_is_not_a_direct_call() {
        let settings =
            contract(&json!({"export":"default","construct":"unknown"})).expect("settings");
        assert!(settings["construct"].is_null());
        assert_eq!(settings["export"], json!([]));
        assert_eq!(settings["invoke"], "respond");
    }

    #[test]
    fn declared_names_and_folders_reach_the_host_in_one_form() {
        let settings = contract(&json!({
            "export": "app.make", "invoke": 5, "assetRoots": ["/public//", null, "a/b", 3],
            "manifest": {"module": "routes.cjs", "export": "default.table"},
        }))
        .expect("settings");
        assert_eq!(settings["export"], json!(["app", "make"]));
        assert_eq!(settings["invoke"], "5");
        assert_eq!(settings["assetRoots"], json!(["public", "", "a/b", "3"]));
        assert_eq!(
            settings["manifest"],
            json!({"module": "routes.cjs", "export": ["default", "table"]})
        );
        let settings = contract(&json!({"export": "", "manifest": {}})).expect("settings");
        assert_eq!(settings["assetRoots"], json!([""]));
        assert_eq!(settings["manifest"]["export"], json!([]));
        assert!(
            contract(&json!({"export": "a", "manifest": "x"})).expect("settings")["manifest"]
                .is_null()
        );
    }

    #[test]
    fn the_host_checks_both_names_of_a_blocked_module_and_every_operation_once() {
        let sent: Value =
            serde_json::from_slice(&encode(&json!({}), json!(null)).expect("state")).expect("JSON");
        let names = [
            "net",
            "tls",
            "http",
            "https",
            "http2",
            "dns",
            "dns/promises",
            "child_process",
            "worker_threads",
            "dgram",
        ];
        let both: Vec<_> = names
            .iter()
            .flat_map(|name| [(*name).to_owned(), format!("node:{name}")])
            .collect();
        assert_eq!(sent[0]["blocked"], json!(both));
        let operations = &sent[0]["filesystem"];
        for table in [operations, &operations["promises"]] {
            let names: Vec<_> = ["read", "write"]
                .iter()
                .flat_map(|access| table[*access].as_array().expect("names"))
                .collect();
            let unique: std::collections::BTreeSet<_> =
                names.iter().map(|name| name.as_str()).collect();
            assert_eq!(unique.len(), names.len());
        }
        assert!(sent[0]["contract"].is_null());
    }
}
