//! Require an executed result for every staged state.
use super::{required, rows, string, text};
use crate::{Result, files};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const FALLBACK: &str = ": execution unavailable or failed, static fallback";

/// The digest in the name of an executed document file.
fn document_digest(file: &str) -> Option<&str> {
    file.strip_prefix("browserless-dom-")?
        .strip_suffix(".json")
        .filter(|digest| files::is_digest(digest))
}

/// The screens that report an outcome, and whether each one stays unverified.
fn outcomes<'a>(
    source: &BTreeMap<&str, &Value>,
    model: &'a Value,
    label: &str,
) -> Result<BTreeMap<&'a str, bool>> {
    let mut outcomes = BTreeMap::new();
    for diagnostic in rows(model, "diagnostics")? {
        let (code, message) = (string(diagnostic, "code")?, string(diagnostic, "message")?);
        ensure!(
            code != "execution-failed",
            "{label} static fallback {message}"
        );
        let (id, unverified) = if let Some(id) = message.strip_suffix(": executed, unverified") {
            (id, true)
        } else if let Some(id) = message.strip_suffix(": executed") {
            (id, false)
        } else {
            ensure!(
                code != "browserless-execution",
                "{label} malformed execution status"
            );
            ensure!(
                !message.ends_with(FALLBACK),
                "{label} invalid outcome {message}"
            );
            continue;
        };
        let screen = source
            .get(id)
            .filter(|_| !outcomes.contains_key(id))
            .ok_or_else(|| format!("{label} unexpected or duplicate outcome {id}"))?;
        ensure!(
            diagnostic.get("location") == screen.get("location"),
            "{label} misassigned outcome {id}"
        );
        ensure!(
            if unverified {
                !code.trim().is_empty() && code != "browserless-execution"
            } else {
                code == "browserless-execution"
            },
            "{label} invalid outcome {id}"
        );
        outcomes.insert(id, unverified);
    }
    Ok(outcomes)
}

/// The executed document that a screen's root comes from.
fn root_file<'a>(root: &'a Value, original: &Value, label: &str) -> Result<&'a str> {
    let id = text(original, "id");
    let file = text(&root["location"], "file");
    if file.starts_with("browserless-dom-") {
        return Ok(file);
    }
    // Fragment expansion wraps the settled siblings in a source-owned container. A single
    // unrelated DOM node in a static tree cannot establish execution.
    let children = rows(root, "children")?;
    ensure!(
        root["tag"] == "div"
            && root["role"] == "container"
            && !file.is_empty()
            && children.len() >= 2,
        "{label} missing source wrapper {id}"
    );
    ensure!(
        root.get("location") == original.get("location"),
        "{label} misassigned wrapper {id}"
    );
    let file = text(&children[0]["location"], "file");
    ensure!(
        children
            .iter()
            .all(|child| child["kind"] == "element" && child["location"]["file"] == file),
        "{label} mixed wrapper evidence {id}"
    );
    Ok(file)
}

/// Validates the public model boundary without changing the CLI's fallback behavior. Returns how
/// many screens were executed and how many of them stay unverified.
fn require_executed(source: &[Value], model: &Value, label: &str) -> Result<[usize; 2]> {
    let mut expected = source
        .iter()
        .map(|s| Ok((string(s, "id")?, s)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    ensure!(
        !source.is_empty() && source.len() == expected.len(),
        "{label} invalid source IDs"
    );
    let components = required(model, "components")?;
    let roots = components
        .iter()
        .map(|c| Ok((string(c, "id")?, &c["root"])))
        .collect::<Result<BTreeMap<_, _>>>()?;
    ensure!(
        roots.len() == components.len(),
        "{label} duplicate component"
    );
    let outcomes = outcomes(&expected, model, label)?;
    let list = required(model, "files")?;
    let registered = list
        .iter()
        .map(|f| Ok((string(f, "path")?, string(f, "sha256")?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    ensure!(registered.len() == list.len(), "{label} duplicate file");
    for screen in required(model, "screens")? {
        let id = string(screen, "id")?;
        let original = expected
            .remove(id)
            .ok_or_else(|| format!("{label} unexpected or duplicate screen {id}"))?;
        for key in ["component", "route", "routeTemplate", "location"] {
            ensure!(
                screen.get(key) == original.get(key),
                "{label} misassigned screen {id}"
            );
        }
        ensure!(outcomes.contains_key(id), "{label} missing execution {id}");
        let root = roots
            .get(string(screen, "component")?)
            .filter(|root| root["kind"] == "element")
            .ok_or_else(|| format!("{label} missing rendered element {id}"))?;
        let file = root_file(root, original, label)?;
        let digest = document_digest(file);
        ensure!(
            digest.is_some() && registered.get(file).copied() == digest,
            "{label} missing browserless root {id}"
        );
    }
    ensure!(
        expected.is_empty(),
        "{label} dropped IDs {:?}",
        expected.keys()
    );
    let unverified = outcomes.values().filter(|unverified| **unverified).count();
    Ok([outcomes.len(), unverified])
}

pub(crate) fn check_state_bytes(screen: &Value, bytes: &[u8], sha256: &str) -> Result {
    ensure!(files::hex(bytes) == sha256, "State payload digest mismatch");
    require_executed(
        std::slice::from_ref(screen),
        &serde_json::from_slice(bytes)?,
        text(screen, "id"),
    )?;
    Ok(())
}

/// The file of one state of one screen at one width.
pub(crate) fn state_file(width: u64, state: &str, screen: &str) -> String {
    format!(
        "state-{width}-{}.json",
        files::hex(json!([state, screen]).to_string())
    )
}

#[cfg(test)]
mod tests {
    use super::{check_state_bytes, require_executed};
    use crate::files;
    use serde_json::{Value, json};

    fn source() -> Vec<Value> {
        ["route:/", "route:/#overlay:details"]
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                json!({
                    "id": id,
                    "component": format!("doc{i}"),
                    "route": &id[6..],
                    "location": {"file":"index.html","start":i},
                })
            })
            .collect()
    }

    fn model() -> Value {
        let source = source();
        let digests = ["0".repeat(64), "1".repeat(64)];
        let name = |i: usize| format!("browserless-dom-{}.json", digests[i]);
        json!({
            "screens": source,
            "files": [
                {"path":name(0),"sha256":digests[0]},
                {"path":name(1),"sha256":digests[1]},
            ],
            "components": [
                {"id":"doc0","root":{"kind":"element","location":{"file":name(0)}}},
                {"id":"doc1","root":{"kind":"element","location":{"file":name(1)}}},
            ],
            "diagnostics": [
                {
                    "code": "browserless-execution",
                    "message": "route:/: executed",
                    "location": source[0]["location"],
                },
                {
                    "code": "dialog-presentation-unverified",
                    "message": "route:/#overlay:details: executed, unverified",
                    "location": source[1]["location"],
                },
            ],
        })
    }

    fn list<'a>(model: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
        model[key].as_array_mut().expect("list")
    }

    #[test]
    fn the_overlay_counts_separately_in_either_order() {
        let mut model = model();
        list(&mut model, "screens").reverse();
        let counts = require_executed(&source(), &model, "arbitrary").expect("evidence");
        assert_eq!(counts, [2, 1]);
    }

    #[test]
    fn incomplete_or_contradictory_evidence_is_refused() {
        type Change = fn(&mut Value);
        let changes: [(&str, Change); 26] = [
            ("dropped", |m| drop(list(m, "screens").pop())),
            ("duplicate", |m| {
                let first = m["screens"][0].clone();
                list(m, "screens").push(first);
            }),
            ("missing", |m| drop(list(m, "diagnostics").pop())),
            ("repeated", |m| {
                let first = m["diagnostics"][0].clone();
                list(m, "diagnostics").push(first);
            }),
            ("misassigned", |m| {
                m["diagnostics"][0]["location"] = m["screens"][1]["location"].clone();
            }),
            ("unknown", |m| {
                m["diagnostics"][0]["message"] = "other: executed".into();
            }),
            ("swapped", |m| {
                m["screens"][0]["component"] = "doc1".into();
            }),
            ("fallback", |m| {
                m["diagnostics"][1]["code"] = "execution-failed".into();
            }),
            ("renamed fallback", |m| {
                m["diagnostics"][1]["message"] =
                    "route:/#overlay:details: execution unavailable or failed, static fallback"
                        .into();
            }),
            ("malformed", |m| {
                m["diagnostics"][0]["message"] = "route:/ executed".into();
            }),
            ("static", |m| {
                m["components"][0]["root"]["location"]["file"] = "index.html".into();
            }),
            ("absent", |m| drop(list(m, "files").pop())),
            ("mismatch", |m| {
                m["files"][0]["sha256"] = m["files"][1]["sha256"].clone();
            }),
            ("unlisted", |m| {
                m["diagnostics"] = json!({});
            }),
            ("no object", |m| *m = Value::Null),
            ("null component", |m| {
                list(m, "components").push(Value::Null)
            }),
            ("null file", |m| list(m, "files").push(Value::Null)),
            ("null screen", |m| list(m, "screens").push(Value::Null)),
            ("null diagnostic", |m| {
                list(m, "diagnostics").push(Value::Null)
            }),
            ("null template", |m| {
                // A source screen has no template. An explicit null is another value.
                m["screens"][0]["routeTemplate"] = Value::Null;
            }),
            ("absent component list", |m| {
                m["components"] = Value::Null;
            }),
            ("unnamed component", |m| {
                list(m, "components").push(json!({"id":null}));
            }),
            ("unnamed file", |m| {
                list(m, "files").push(json!({"path":null,"sha256":""}));
            }),
            ("undigested file", |m| {
                list(m, "files").push(json!({"path":"index.html"}));
            }),
            ("unnamed diagnostic", |m| {
                list(m, "diagnostics").push(json!({"code":null,"message":"note"}));
            }),
            ("placeholder", |m| {
                m["components"][1]["root"]["kind"] = "placeholder".into();
            }),
        ];
        for (name, change) in changes {
            let mut model = model();
            change(&mut model);
            assert!(
                require_executed(&source(), &model, "future").is_err(),
                "accepted {name} evidence"
            );
        }
    }

    #[test]
    fn a_source_container_needs_settled_siblings_from_one_registered_document() {
        let source = source();
        let mut model = model();
        let child = model["components"][0]["root"].clone();
        let other = model["components"][1]["root"].clone();
        model["components"][0]["root"] = json!({
            "kind": "element",
            "tag": "div",
            "role": "container",
            "location": source[0]["location"],
            "children": [child, child],
        });
        let check = |model: &Value| require_executed(&source, model, "unknown");
        assert_eq!(check(&model).expect("evidence"), [2, 1]);
        let refused = |change: &dyn Fn(&mut Value), reason: &str| {
            let mut model = model.clone();
            change(&mut model["components"][0]["root"]);
            let error = check(&model).expect_err("refusal").to_string();
            assert!(error.contains(reason), "{error}");
        };
        refused(
            &|root| root["location"] = source[1]["location"].clone(),
            "misassigned wrapper",
        );
        refused(&|root| root["children"][1] = other.clone(), "mixed wrapper");
        refused(
            &|root| {
                root["children"][1] = json!({"kind":"element","location":{"file":"source.html"}});
            },
            "mixed wrapper",
        );
        for children in [json!({}), json!("two"), json!([child, null])] {
            refused(
                &|root| root["children"] = children.clone(),
                "Expected a list of children",
            );
        }
        refused(
            &|root| drop(root["children"].as_array_mut().expect("children").pop()),
            "missing source wrapper",
        );
    }

    #[test]
    fn swapped_payloads_of_one_screen_fail_the_digest() {
        let screen = &source()[0];
        let bytes = json!({"screens":[screen],"state":"empty"}).to_string();
        let swapped = json!({"screens":[screen],"state":"error"}).to_string();
        let error = check_state_bytes(screen, swapped.as_bytes(), &files::hex(bytes))
            .expect_err("refusal")
            .to_string();
        assert!(error.contains("digest mismatch"), "{error}");
    }
}
