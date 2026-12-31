//! Require an executed result for every staged state.
use super::{required, rows, string, text};
use crate::{Result, files};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A screen ID and its outcome. The ID is not empty and stays on one line.
const OUTCOME: &str = r"^([^\n\r\x{2028}\x{2029}]+): (executed|executed, unverified|execution unavailable or failed, static fallback)$";

/// The digest in the name of an executed document file.
fn document_digest(file: &str) -> Option<&str> {
    file.strip_prefix("browserless-dom-")?
        .strip_suffix(".json")
        .filter(|digest| files::is_digest(digest))
}

/// Whether JavaScript trims the character, as the retired rule did.
fn blank(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// The screens that report an outcome, and whether each one stays unverified.
fn outcomes<'a>(
    source: &BTreeMap<&str, &Value>,
    model: &'a Value,
    label: &str,
) -> Result<BTreeMap<&'a str, bool>> {
    let pattern = Regex::new(OUTCOME)?;
    let mut outcomes = BTreeMap::new();
    for diagnostic in rows(model, "diagnostics")? {
        let (code, message) = (string(diagnostic, "code")?, string(diagnostic, "message")?);
        ensure!(
            code != "execution-failed",
            "{label} static fallback {message}"
        );
        let Some((_, [id, outcome])) = pattern.captures(message).map(|found| found.extract())
        else {
            ensure!(
                code != "browserless-execution",
                "{label} malformed execution status"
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
        let unverified = outcome == "executed, unverified";
        ensure!(
            if unverified {
                !code.chars().all(blank) && code != "browserless-execution"
            } else {
                outcome == "executed" && code == "browserless-execution"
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
pub(super) fn require_executed(source: &[Value], model: &Value, label: &str) -> Result<[usize; 2]> {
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
    use super::{blank, check_state_bytes, outcomes, require_executed};
    use crate::files;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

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
    fn a_blank_code_holds_only_what_javascript_trims() {
        let expected: Vec<_> = "\t\n\u{b}\u{c}\r \u{a0}\u{1680}"
            .chars()
            .chain('\u{2000}'..='\u{200a}')
            .chain("\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}".chars())
            .collect();
        let found: Vec<_> = ('\0'..=char::MAX).filter(|c| blank(*c)).collect();
        assert_eq!(found, expected);
    }

    /// Every branch of an execution message: its two outcomes, the fallback and other notes.
    #[test]
    fn an_outcome_names_one_screen_on_one_line() {
        const RUN: &str = "browserless-execution";
        const NOTE: &str = "dialog-presentation-unverified";
        const FALLBACK: &str = "execution unavailable or failed, static fallback";
        let read = |id: &str, message: &str, code: &str| {
            let screen = json!({"id":id});
            let model = json!({"diagnostics":[{"code":code,"message":message}]});
            outcomes(&BTreeMap::from([(id, &screen)]), &model, "site")
                .map(|found| found.get(id).copied())
                .map_err(|error| error.to_string())
        };
        let refused = |id: &str, message: &str, code: &str, reason: &str| {
            let error = read(id, message, code).expect_err(message);
            assert!(error.contains(reason), "{message:?}: {error}");
        };
        for id in [
            "route:/",
            "route:/a: b",
            ": executed",
            "route:/: executed",
            "route:/: executed, unverified",
            " ",
            "\u{85}",
        ] {
            let [executed, unverified, fallback] =
                ["executed", "executed, unverified", FALLBACK].map(|end| format!("{id}: {end}"));
            assert_eq!(read(id, &executed, RUN), Ok(Some(false)));
            assert_eq!(read(id, &unverified, NOTE), Ok(Some(true)));
            refused(id, &executed, NOTE, "invalid outcome");
            for code in [RUN, "", " ", "\u{feff}"] {
                refused(id, &unverified, code, "invalid outcome");
            }
            for code in [RUN, NOTE] {
                refused(id, &fallback, code, "invalid outcome");
                refused("other", &executed, code, "unexpected");
            }
        }
        assert_eq!(
            read("a", "a: executed, unverified", "\u{85}"),
            Ok(Some(true))
        );
        // These name no screen, so they are ordinary notes and never evidence.
        for id in ["", "\n", "a\nb", "a\rb", "a\u{2028}b", "a\u{2029}b", "a\n"] {
            for end in ["executed", "executed, unverified", FALLBACK] {
                let message = format!("{id}: {end}");
                refused(id, &message, RUN, "malformed execution status");
                assert_eq!(read(id, &message, NOTE), Ok(None), "{message:?}");
            }
        }
        for message in [
            "",
            "note",
            "a:executed",
            "a: Executed",
            "a: executed\n",
            "a: executed.",
        ] {
            refused("a", message, RUN, "malformed execution status");
            assert_eq!(read("a", message, NOTE), Ok(None), "{message:?}");
        }
        for message in ["note", "a: executed"] {
            refused("a", message, "execution-failed", "static fallback");
        }
    }

    #[test]
    fn a_name_or_note_that_is_not_a_string_is_refused() {
        for value in [
            None,
            Some(Value::Null),
            Some(json!(1)),
            Some(json!(true)),
            Some(json!({})),
            Some(json!([])),
        ] {
            let set = |object: &mut Value, key: &str| match &value {
                Some(value) => object[key] = value.clone(),
                None => drop(object.as_object_mut().expect("object").remove(key)),
            };
            let refused = |source: &[Value], model: &Value, key: &str| {
                let error = require_executed(source, model, "site").expect_err("refusal");
                assert_eq!(error.to_string(), format!("Expected a string {key}"));
            };
            for key in ["code", "message"] {
                let mut model = model();
                let mut note = json!({"code":"note","message":"unrelated"});
                list(&mut model, "diagnostics").push(note.clone());
                require_executed(&source(), &model, "site").expect("evidence");
                set(&mut note, key);
                model["diagnostics"][2] = note;
                refused(&source(), &model, key);
            }
            // The source, the screen and the component agree on the same invalid name.
            let (mut source, mut model) = (source(), model());
            set(&mut source[0], "component");
            set(&mut model["screens"][0], "component");
            set(&mut model["components"][0], "id");
            refused(&source, &model, "id");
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
