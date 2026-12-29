//! The private host reports descriptors, live API results and JavaScript exceptions.
//! Keep compiler selection diagnostics and the public session envelopes here.
use serde_json::{Value, json};

const METHODS: &[(&str, &str)] = &[
    ("API", "createSnapshot"),
    ("API", "updateSnapshot"),
    ("Checker", "getTypeAtPosition"),
    ("Checker", "getTypeOfSymbol"),
    ("Checker", "typeToString"),
    ("Checker", "getPropertiesOfType"),
    ("Checker", "getIndexInfosOfType"),
    ("Checker", "getSignaturesOfType"),
    ("Checker", "isArrayType"),
    ("Checker", "getTypeArguments"),
    ("Program", "getSourceFile"),
    ("Program", "getSourceFileNames"),
    ("Program", "getSyntacticDiagnostics"),
    ("Checker", "getSymbolAtLocation"),
    ("Checker", "getAliasedSymbol"),
    ("Checker", "isUnknownSymbol"),
    ("Checker", "getExportsOfModule"),
    ("Checker", "getImmediateAliasedSymbol"),
];

pub(super) fn descriptors() -> Value {
    json!(METHODS)
}

/// The parts of the API as diagnostics name them, for the probe of a compiler.
pub(super) fn parts(compiler: &Value) -> Value {
    let name = |part: &str| {
        let specifier = compiler["api"][part].as_str().map(str::to_owned);
        specifier.unwrap_or_else(|| format!("typescript/{part} or typescript/unstable/{part}"))
    };
    json!({
        "selected":!compiler.is_null(),
        "syncExportName":name("sync"),
        "astExportName":name("ast"),
    })
}

/// Whether a snapshot makes its successor, as in TypeScript 7.1. In 7.0 the API makes each one.
pub(super) fn has_snapshots(facts: &Value) -> bool {
    facts["probe"]["methods"][0] == true
}

/// The calls of this generation of the API.
pub(super) fn calls(snapshots: bool) -> Value {
    if snapshots {
        json!({"create":"createSnapshot","configured":"getConfiguredProject","updates":"snapshot"})
    } else {
        json!({"create":"updateSnapshot","configured":"getProject","updates":"api"})
    }
}

pub(super) fn startup(mut facts: Value) -> Result<Value, String> {
    let invalid = || "compiler service returned an invalid capability probe".to_owned();
    let probe = facts
        .as_object_mut()
        .and_then(|v| v.remove("probe"))
        .ok_or_else(invalid)?;
    let methods = probe["methods"]
        .as_array()
        .filter(|v| v.len() == METHODS.len())
        .ok_or_else(invalid)?;
    let mut present = Vec::new();
    let mut missing = Vec::new();
    let mut record = |name: &str, available: bool| {
        if available {
            &mut present
        } else {
            &mut missing
        }
        .push(name.to_owned());
    };
    record(
        probe["syncExportName"].as_str().ok_or_else(invalid)?,
        probe["api"].as_bool().ok_or_else(invalid)?,
    );
    let create = methods[0].as_bool().ok_or_else(invalid)?;
    let update = methods[1].as_bool().ok_or_else(invalid)?;
    record(
        if create {
            "API.createSnapshot"
        } else if update {
            "API.updateSnapshot"
        } else {
            "API.createSnapshot or API.updateSnapshot"
        },
        create || update,
    );
    for ((owner, method), found) in METHODS.iter().zip(methods).skip(2) {
        if *owner == "Program" && *method == "getSourceFile" {
            record(
                probe["astExportName"].as_str().ok_or_else(invalid)?,
                probe["syntax"].as_bool().ok_or_else(invalid)?,
            );
        }
        record(
            &format!("{owner}.{method}"),
            found.as_bool().ok_or_else(invalid)?,
        );
    }
    let discovery = &facts["compilerDiscovery"];
    let selected = probe["selected"].as_bool().ok_or_else(invalid)?;
    let reason = if discovery["status"] != "selected" || !selected {
        let version = facts["compiler"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("unavailable");
        Some(
            discovery["reason"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    format!("project requires official stable TypeScript 7.x; found {version}")
                }),
        )
    } else if !missing.is_empty() {
        Some(format!(
            "installed TypeScript does not expose {}",
            missing.join(", ")
        ))
    } else {
        None
    };
    facts["protocol"] = 1.into();
    facts["capabilities"] = json!(present);
    if facts.get("compiler").is_none() {
        facts["compiler"] = Value::Null;
    }
    if let Some(reason) = reason {
        facts["status"] = "unavailable".into();
        facts["reason"] = reason.into();
    } else {
        facts["status"] = "ready".into();
    }
    Ok(facts)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operation {
    Open,
    Call,
    Finish,
    Health,
}

impl Operation {
    pub(super) fn parse(request: &Value) -> Result<Self, String> {
        match request["op"].as_str() {
            Some("inspectFiles" | "inspectProgramFiles" | "query") => Ok(Self::Open),
            Some("call") => Ok(Self::Call),
            Some("finish") => Ok(Self::Finish),
            Some("health") => Ok(Self::Health),
            _ => Err("unknown operation".into()),
        }
    }

    pub(super) fn command(self, mut request: Value, id: u64, sample: bool) -> Value {
        request["id"] = id.into();
        if self == Self::Open {
            request["op"] = "open".into();
            if request["openFiles"].as_array().is_none_or(Vec::is_empty) {
                request
                    .as_object_mut()
                    .expect("operation object")
                    .remove("openFiles");
            }
        }
        if self != Self::Call {
            request["sample"] = sample.into();
        }
        request
    }

    pub(super) fn response(self, startup: &Value, mut raw: Value) -> Result<Value, String> {
        if let Some(error) = raw.get("error") {
            return Err(error
                .as_str()
                .unwrap_or("compiler service error")
                .to_owned());
        }
        let mut reply = json!({"id":raw["id"],"status":"ok"});
        match self {
            Self::Call => {
                if let Some(value) = raw.get_mut("value") {
                    reply["value"] = value.take();
                }
            }
            Self::Finish => reply["memoryBytes"] = raw["memoryBytes"].take(),
            Self::Open => {
                reply["compiler"] = startup["compiler"].clone();
                reply["compilerProvenance"] = startup["compilerProvenance"].clone();
                reply["memoryBytes"] = raw["memoryBytes"].take();
            }
            Self::Health => {
                reply["health"] = json!({
                    "ok": startup["status"] == "ready" && raw["rss"].is_u64(),
                    "compiler": startup["compiler"],
                    "capabilities": startup["capabilities"],
                    "compilerProvenance": startup["compilerProvenance"],
                    "memoryBytes": raw["memoryBytes"],
                });
            }
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Value {
        json!({
            "probe": {
                "methods": vec![true; METHODS.len()],
                "api":true,"syntax":true,"selected":true,
                "syncExportName":"typescript/sync","astExportName":"typescript/ast"
            },
            "compiler":"7.1.2", "compilerDiscovery":{"status":"selected"}
        })
    }

    #[test]
    fn snapshot_preference_and_export_order_follow_the_compiler_contract() {
        for (create, expected) in [(true, "API.createSnapshot"), (false, "API.updateSnapshot")] {
            let mut raw = facts();
            raw["probe"]["methods"][0] = create.into();
            let result = startup(raw).expect("probe");
            assert_eq!(result["status"], "ready");
            assert_eq!(result["capabilities"][0], "typescript/sync");
            assert_eq!(result["capabilities"][1], expected);
            assert_eq!(result["capabilities"][10], "typescript/ast");
            assert!(result.get("probe").is_none());
            assert!(result.get("reason").is_none());
        }
    }

    #[test]
    fn each_generation_of_the_api_has_its_own_calls_and_names() {
        let mut raw = facts();
        assert!(has_snapshots(&raw));
        assert_eq!(calls(true)["configured"], "getConfiguredProject");
        raw["probe"]["methods"][0] = false.into();
        assert!(!has_snapshots(&raw));
        assert_eq!(calls(false)["create"], "updateSnapshot");
        let old = parts(&json!({"api":{"sync":"typescript/unstable/sync","ast":null}}));
        assert_eq!(old["syncExportName"], "typescript/unstable/sync");
        assert_eq!(
            old["astExportName"],
            "typescript/ast or typescript/unstable/ast"
        );
        assert_eq!(parts(&Value::Null)["selected"], false);
    }

    #[test]
    fn discovery_failure_precedes_missing_apis_and_retains_evidence() {
        let mut raw = facts();
        for index in [0, 1, 3, 12] {
            raw["probe"]["methods"][index] = false.into();
        }
        raw["probe"]["syntax"] = false.into();
        let missing = startup(raw.clone()).expect("probe");
        assert_eq!(missing["status"], "unavailable");
        assert_eq!(
            missing["reason"],
            "installed TypeScript does not expose API.createSnapshot or API.updateSnapshot, Checker.getTypeOfSymbol, typescript/ast, Program.getSyntacticDiagnostics"
        );
        raw["compilerDiscovery"] = json!({"status":"ambiguous","reason":"two aliases"});
        let discovery = startup(raw.clone()).expect("probe");
        assert_eq!(discovery["reason"], "two aliases");
        assert_eq!(discovery["capabilities"], missing["capabilities"]);
        raw["compilerDiscovery"] = json!({"status":"unavailable"});
        assert_eq!(
            startup(raw).expect("probe")["reason"],
            "project requires official stable TypeScript 7.x; found 7.1.2"
        );
    }

    #[test]
    fn malformed_probes_cannot_start_a_session() {
        for methods in [json!([]), json!(vec![0; METHODS.len()]), Value::Null] {
            let mut raw = facts();
            raw["probe"]["methods"] = methods;
            assert_eq!(
                startup(raw).expect_err("probe"),
                "compiler service returned an invalid capability probe"
            );
        }
    }

    #[test]
    fn only_open_operations_select_project_files() {
        for op in ["query", "inspectFiles", "inspectProgramFiles"] {
            let request = json!({"op":op,"refresh":{"changed":["a"]},"openFiles":["b"]});
            let command = Operation::parse(&request)
                .expect("known")
                .command(request, 7, true);
            assert_eq!(
                command,
                json!({"op":"open","id":7,"sample":true,"refresh":{"changed":["a"]},"openFiles":["b"]})
            );
        }
        for request in [
            Value::Null,
            json!({}),
            json!({"op":"start"}),
            json!({"op":"other"}),
        ] {
            assert_eq!(
                Operation::parse(&request).expect_err("unknown"),
                "unknown operation"
            );
        }
    }

    #[test]
    fn undefined_and_null_checker_values_remain_distinct() {
        let call = |raw| Operation::Call.response(&Value::Null, raw).expect("call");
        assert_eq!(call(json!({"id":4})), json!({"id":4,"status":"ok"}));
        assert_eq!(
            call(json!({"id":4,"value":null})),
            json!({"id":4,"status":"ok","value":null})
        );
    }
}
