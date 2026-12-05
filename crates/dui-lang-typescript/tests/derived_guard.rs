//! Short-circuit guards stay versioned expressions when one operand is unresolved.
//! The public fixture is issue #508's clean-room file, byte for byte.

use dui_core::source_model as m;
use dui_lang_typescript::{
    ParseCache, WatchedEntries, extract, extract_entries, extract_entries_watched,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const PUBLIC_SHA: &str = "3de7019f1b9c8c2c178fd14d5853c5c0b13e0f002a59b04ce76422bb7b94d666";

fn public_bytes() -> &'static [u8] {
    include_bytes!("fixtures/login-guard-public.tsx")
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn write_project(dir: &Path, source: &str) {
    fs::write(dir.join("Access.tsx"), source).expect("entry");
}

fn model_from(source: &str) -> m::SourceModel {
    let dir = tempfile::tempdir().expect("temp project");
    write_project(dir.path(), source);
    extract(dir.path(), Path::new("Access.tsx")).expect("extract")
}

fn access(model: &m::SourceModel) -> &m::Component {
    model
        .components
        .iter()
        .find(|component| component.name == "Access")
        .expect("Access")
}

fn slot<'a>(component: &'a m::Component, name: &str) -> &'a m::Slot {
    component
        .slots
        .iter()
        .find(|slot| slot.name == name)
        .unwrap_or_else(|| panic!("missing slot {name}"))
}

fn public_source() -> &'static str {
    std::str::from_utf8(public_bytes()).expect("utf8 fixture")
}

#[test]
fn public_fixture_matches_issue_508_sha() {
    assert_eq!(sha256(public_bytes()), PUBLIC_SHA);
    assert!(public_bytes().ends_with(b"\n"));
}

#[test]
fn null_record_keeps_the_guard_and_selects_the_form_without_the_predicate() {
    let model = model_from(public_source());
    let component = access(&model);
    let record = slot(component, "record");
    let guard = slot(component, "needsPrompt");
    let initial = guard.initial.as_ref().expect("guard expression");
    assert!(
        matches!(
            initial,
            m::Expr::Binary { operator, .. } if operator == "&&"
        ),
        "the guard must stay a short-circuit expression, not a bare external slot: {initial:#?}"
    );
    let m::Expr::Binary {
        operator,
        left,
        right,
    } = initial
    else {
        unreachable!("guard shape");
    };
    assert_eq!(operator, "&&");
    assert_eq!(
        comparison(left),
        ("!==", Side::Slot, Side::Null),
        "session !== null stays ordered"
    );
    let m::Expr::Unary { operator, value } = right.as_ref() else {
        panic!("negated predicate must stay a unary expression: {right:#?}");
    };
    assert_eq!(operator, "!");
    let m::Expr::Opaque { text, reads } = value.as_ref() else {
        panic!("only the call is unresolved: {value:#?}");
    };
    assert_eq!(text, "needsReview(record)");
    assert_eq!(
        reads.len(),
        1,
        "provenance is the record read, not a call: {reads:#?}"
    );
    assert!(
        matches!(&reads[0], m::Expr::Slot { slot, path } if slot == &record.id && path.is_empty()),
        "{reads:#?}"
    );

    let branch = branch(&component.root);
    assert!(
        matches!(&branch.on, m::Expr::Slot { slot, path } if slot == &guard.id && path.is_empty()),
        "the branch binds the guard slot: {:#?}",
        branch.on
    );
    let form = arm(branch, &m::Match::Otherwise);
    let prompt = arm(branch, &m::Match::Truthy(true));
    assert!(
        texts(prompt)
            .iter()
            .any(|text| text.contains("Review profile"))
    );
    assert!(
        texts(form)
            .iter()
            .any(|text| text.contains("Email address"))
    );
    assert!(texts(form).iter().any(|text| text.contains("Continue")));
    assert!(has_control(form, "input", "email"));
    assert!(has_control(form, "button", "submit"));
    assert!(
        !texts(form)
            .iter()
            .any(|text| text.contains("Review profile"))
    );

    let mut supplied = BTreeMap::new();
    // A predicate result is present so a reducer that evaluated the call would flip the guard.
    supplied.insert("needsReview(record)".into(), json!(false));
    let unknown = settle(component, &BTreeMap::new(), &supplied);
    assert!(
        !unknown.contains_key(&guard.id),
        "an unknown record stays unknown: {unknown:#?}"
    );
    let mut record_null = BTreeMap::new();
    record_null.insert(record.id.clone(), Value::Null);
    let logged_out = settle(component, &record_null, &supplied);
    assert_eq!(
        logged_out.get(&guard.id),
        Some(&json!(false)),
        "null record short-circuits to false before the predicate"
    );
    let mut present = BTreeMap::new();
    present.insert(record.id.clone(), json!({ "id": "person" }));
    let unresolved = settle(component, &present, &BTreeMap::new());
    assert!(
        !unresolved.contains_key(&guard.id),
        "a non-null record with no predicate stays unknown: {unresolved:#?}"
    );
    let mut decided = BTreeMap::new();
    decided.insert("needsReview(record)".into(), json!(false));
    let shown = settle(component, &present, &decided);
    assert_eq!(shown.get(&guard.id), Some(&json!(true)));
}

#[test]
fn equality_orders_and_opposites_fold_only_when_both_values_are_known() {
    for (comparison_src, null_result, present_result) in [
        ("record !== null", false, true),
        ("null !== record", false, true),
        ("record === null", true, false),
        ("null === record", true, false),
    ] {
        let source = guard_source(&format!("{comparison_src} && !needsReview(record)"));
        let model = model_from(&source);
        let component = access(&model);
        let record = slot(component, "record");
        let guard = slot(component, "needsPrompt");
        let initial = guard.initial.as_ref().expect(comparison_src);
        let m::Expr::Binary { left, .. } = initial else {
            panic!("{comparison_src} dropped the expression: {initial:#?}");
        };
        let (operator, _, _) = comparison(left);
        assert!(
            operator == "!==" || operator == "===",
            "{comparison_src} left is {operator}"
        );
        assert_eq!(
            left_is_null(left),
            comparison_src.starts_with("null"),
            "{comparison_src}"
        );

        let mut tempting = BTreeMap::new();
        // `!false` is true. Using it where the comparison already decided would hide a missed short-circuit.
        tempting.insert("needsReview(record)".into(), json!(false));
        assert!(
            !settle(component, &BTreeMap::new(), &tempting).contains_key(&guard.id),
            "{comparison_src} must not invent a comparison for an unknown record"
        );
        let mut record_null = BTreeMap::new();
        record_null.insert(record.id.clone(), Value::Null);
        if null_result {
            let when_null = settle(component, &record_null, &BTreeMap::new());
            assert!(
                !when_null.contains_key(&guard.id),
                "{comparison_src} is true for null, so the unresolved predicate stays unknown: {when_null:#?}"
            );
        } else {
            let when_null = settle(component, &record_null, &tempting);
            assert_eq!(
                when_null.get(&guard.id),
                Some(&json!(false)),
                "{comparison_src}"
            );
        }
        let mut present = BTreeMap::new();
        present.insert(record.id.clone(), json!({ "id": "person" }));
        if present_result {
            let when_present = settle(component, &present, &BTreeMap::new());
            assert!(!when_present.contains_key(&guard.id), "{comparison_src}");
        } else {
            let when_present = settle(component, &present, &tempting);
            assert_eq!(
                when_present.get(&guard.id),
                Some(&json!(false)),
                "{comparison_src} is false for a non-null record and must short-circuit"
            );
        }
    }
}

#[test]
fn unresolved_call_in_strict_equality_is_preserved_but_not_evaluated() {
    let model = model_from(&guard_source("needsReview(record) !== null"));
    let component = access(&model);
    let guard = slot(component, "needsPrompt");
    let Some(m::Expr::Binary {
        operator,
        left,
        right,
    }) = &guard.initial
    else {
        panic!(
            "strict equality must preserve its operands: {:#?}",
            guard.initial
        );
    };
    assert_eq!(operator, "!==");
    assert!(
        matches!(left.as_ref(), m::Expr::Opaque { text, .. } if text == "needsReview(record)"),
        "the runtime call stays an opaque operand: {left:#?}"
    );
    assert!(
        matches!(right.as_ref(), m::Expr::Literal { value } if value.is_null()),
        "the literal operand stays literal: {right:#?}"
    );
    assert!(
        !settle(component, &BTreeMap::new(), &BTreeMap::new()).contains_key(&guard.id),
        "an unresolved call must not decide strict equality"
    );
    let mut expressions = BTreeMap::new();
    expressions.insert("needsReview(record)".to_owned(), Value::Null);
    assert_eq!(
        settle(component, &BTreeMap::new(), &expressions).get(&guard.id),
        Some(&json!(false)),
        "only an explicit input may decide the preserved comparison"
    );
}

#[test]
fn literal_false_null_and_unknown_operands_keep_javascript_values() {
    // The supplied predicate is `false`, so `!needsReview(record)` would be true if evaluated.
    let cases = [
        (
            "false && !needsReview(record)",
            None,
            true,
            Some(json!(false)),
        ),
        (
            "record !== null && null",
            Some(Value::Null),
            true,
            Some(json!(false)),
        ),
        (
            "record !== null && null",
            Some(json!({})),
            true,
            Some(Value::Null),
        ),
        ("record !== null && null", None, true, None),
        ("0 && !needsReview(record)", None, true, Some(json!(0))),
        (
            "null && !needsReview(record)",
            None,
            true,
            Some(Value::Null),
        ),
        ("\"\" && !needsReview(record)", None, true, Some(json!(""))),
        ("\"session\" && !needsReview(record)", None, false, None),
        (
            "\"session\" && !needsReview(record)",
            None,
            true,
            Some(json!(true)),
        ),
    ];
    for (guard_expr, record_value, supply_predicate, expected) in cases {
        let model = model_from(&literal_guard(guard_expr));
        let component = access(&model);
        let guard = slot(component, "needsPrompt");
        assert!(
            guard.initial.is_some(),
            "{guard_expr} dropped the expression: {:#?}",
            guard.initial
        );
        let mut explicit = BTreeMap::new();
        if let Some(value) = record_value {
            explicit.insert(slot(component, "record").id.clone(), value);
        }
        let mut expressions = BTreeMap::new();
        if supply_predicate {
            expressions.insert("needsReview(record)".into(), json!(false));
        }
        let settled = settle(component, &explicit, &expressions);
        match expected {
            Some(value) => assert_eq!(settled.get(&guard.id), Some(&value), "{guard_expr}"),
            None => assert!(
                !settled.contains_key(&guard.id),
                "{guard_expr} inferred {:#?}",
                settled.get(&guard.id)
            ),
        }
    }
}

#[test]
fn or_and_nullish_short_circuit_only_on_a_known_deciding_operand() {
    // The supplied predicate is `true`, so `!needsReview(record)` would be false if evaluated.
    let cases = [
        ("false || !needsReview(record)", false, None),
        ("true || !needsReview(record)", true, Some(json!(true))),
        ("0 || !needsReview(record)", false, None),
        (
            "\"logo\" || !needsReview(record)",
            true,
            Some(json!("logo")),
        ),
        ("null ?? !needsReview(record)", false, None),
        ("false ?? !needsReview(record)", true, Some(json!(false))),
        ("0 ?? !needsReview(record)", true, Some(json!(0))),
        (
            "\"logo\" ?? !needsReview(record)",
            true,
            Some(json!("logo")),
        ),
    ];
    for (guard_expr, supply_predicate, expected) in cases {
        let model = model_from(&literal_guard(guard_expr));
        let component = access(&model);
        let guard = slot(component, "needsPrompt");
        let initial = guard.initial.as_ref().expect(guard_expr);
        assert!(
            matches!(initial, m::Expr::Binary { operator, .. } if operator == "||" || operator == "??"),
            "{guard_expr}: {initial:#?}"
        );
        let mut expressions = BTreeMap::new();
        if supply_predicate {
            expressions.insert("needsReview(record)".into(), json!(true));
        }
        let settled = settle(component, &BTreeMap::new(), &expressions);
        match &expected {
            Some(value) => assert_eq!(settled.get(&guard.id), Some(value), "{guard_expr}"),
            None => assert!(
                !settled.contains_key(&guard.id),
                "{guard_expr}: {settled:#?}"
            ),
        }
    }
}

#[test]
fn depth_bound_keeps_an_outer_false_and_leaves_the_tail_unresolved() {
    let mut nested = "needsReview(record)".to_string();
    for _ in 0..30 {
        nested = format!("true && ({nested})");
    }
    let guard_expr = format!("false && ({nested})");
    let model = model_from(&literal_guard(&guard_expr));
    let component = access(&model);
    let guard = slot(component, "needsPrompt");
    let initial = guard.initial.as_ref().expect("bounded expression");
    assert!(
        matches!(initial, m::Expr::Binary { operator, left, .. } if operator == "&&" && matches!(left.as_ref(), m::Expr::Literal { value } if value == &json!(false))),
        "{initial:#?}"
    );
    let mut expressions = BTreeMap::new();
    expressions.insert("needsReview(record)".into(), json!(false));
    let settled = settle(component, &BTreeMap::new(), &expressions);
    assert_eq!(settled.get(&guard.id), Some(&json!(false)));
}

/// Guard expression recorded for product f4a8e05. Pixel captures stay valid while this matches.
/// Key order here is the recorded document. Semantic equality does not depend on it.
const MEASURED_F4A8E05_GUARD: &str = r#"{
  "kind": "binary",
  "operator": "&&",
  "left": {
    "kind": "binary",
    "operator": "!==",
    "left": { "kind": "slot", "slot": "Access.tsx#Access.record" },
    "right": { "kind": "literal", "value": null }
  },
  "right": {
    "kind": "unary",
    "operator": "!",
    "value": {
      "kind": "opaque",
      "text": "needsReview(record)",
      "reads": [{ "kind": "slot", "slot": "Access.tsx#Access.record" }]
    }
  }
}"#;

/// `serde_json::Value` sorts object keys. Linux job 141098053828 serialized this
/// exact string and digested it as `b7f12034...`. A Python insertion-order digest
/// (`a8bc2479...`) is a different encoding of the same value.
const MEASURED_F4A8E05_GUARD_SERDE: &str = r#"{"kind":"binary","left":{"kind":"binary","left":{"kind":"slot","slot":"Access.tsx#Access.record"},"operator":"!==","right":{"kind":"literal","value":null}},"operator":"&&","right":{"kind":"unary","operator":"!","value":{"kind":"opaque","reads":[{"kind":"slot","slot":"Access.tsx#Access.record"}],"text":"needsReview(record)"}}}"#;

#[test]
fn public_fixture_guard_matches_the_measured_f4a8e05_expression() {
    let model = model_from(public_source());
    let guard = slot(access(&model), "needsPrompt");
    let initial = guard.initial.as_ref().expect("guard expression");
    let measured: Value = serde_json::from_str(MEASURED_F4A8E05_GUARD).expect("recorded json");
    let actual = serde_json::to_value(initial).expect("serialize guard");
    assert_eq!(actual, measured, "public fixture guard expression changed");
    let encoded = serde_json::to_string(&actual).expect("canonical");
    assert_eq!(
        encoded, MEASURED_F4A8E05_GUARD_SERDE,
        "canonical guard encoding changed"
    );
    assert_eq!(
        sha256(encoded.as_bytes()),
        "b7f12034c5232dcdae5c76c1c13c1536f3f9222f9e79b90383f3ef959ece409f",
        "canonical guard digest changed: {encoded}"
    );
}

#[test]
fn nested_guard_inside_an_opaque_call_keeps_the_inner_predicate_read() {
    let source = props_guard("ready && needsReview(flag && hidden(record))");
    let model = model_from(&source);
    let component = access(&model);
    let ready = slot(component, "ready");
    let flag = slot(component, "flag");
    let record = slot(component, "record");
    let guard = slot(component, "needsPrompt");
    let initial = guard.initial.as_ref().expect("outer guard");
    let m::Expr::Binary {
        operator,
        left,
        right,
    } = initial
    else {
        panic!("outer guard dropped: {initial:#?}");
    };
    assert_eq!(operator, "&&");
    assert!(is_slot(left, &ready.id), "{left:#?}");
    let m::Expr::Opaque { text, reads } = right.as_ref() else {
        panic!("the call stays opaque: {right:#?}");
    };
    assert_eq!(text, "needsReview(flag && hidden(record))");
    assert!(
        reads.iter().any(|read| is_slot(read, &flag.id)),
        "the nested guard's flag is a direct read: {reads:#?}"
    );
    assert!(
        reads.iter().any(|read| is_slot(read, &record.id)),
        "the nested opaque predicate's record read must be carried: {reads:#?}"
    );

    let mut known = BTreeMap::new();
    known.insert(ready.id.clone(), json!(true));
    known.insert(flag.id.clone(), json!(false));
    known.insert(record.id.clone(), json!({ "id": "person" }));
    let unresolved = settle(component, &known, &BTreeMap::new());
    assert!(
        !unresolved.contains_key(&guard.id),
        "a known-false flag inside the call does not decide the outer guard: {unresolved:#?}"
    );

    known.insert(ready.id.clone(), json!(false));
    let mut expressions = BTreeMap::new();
    expressions.insert(text.clone(), json!(true));
    assert_eq!(
        settle(component, &known, &expressions).get(&guard.id),
        Some(&json!(false)),
        "a known-false left operand still short-circuits before the opaque call"
    );
}

#[test]
fn depth_budget_records_a_slot_at_the_last_open_level_and_stops_at_the_cutoff() {
    let open = wrap_call(22);
    let open_model = model_from(&literal_guard(&open));
    let open_guard = slot(access(&open_model), "needsPrompt");
    let open_initial = open_guard.initial.as_ref().expect("in-budget guard");
    let open_tail = spine_opaque(open_initial);
    let m::Expr::Opaque { text, reads } = open_tail else {
        panic!("in-budget tail is opaque: {open_tail:#?}");
    };
    assert_eq!(text, "needsReview(record)");
    let record = slot(access(&open_model), "record");
    // Twenty-two `&&` nodes enter the call at depth 22. The argument identifier
    // is one expression lower, at 23. The `arguments` wrapper is not a level.
    assert!(
        reads.iter().any(|read| is_slot(read, &record.id)),
        "depth 22 still has budget for the call's record read: {reads:#?}"
    );
    assert_eq!(
        settle(access(&open_model), &BTreeMap::new(), &BTreeMap::new()).get(&open_guard.id),
        Some(&json!(false))
    );

    let closed = wrap_call(24);
    let closed_model = model_from(&literal_guard(&closed));
    let closed_guard = slot(access(&closed_model), "needsPrompt");
    let closed_initial = closed_guard.initial.as_ref().expect("cutoff guard");
    let closed_tail = spine_opaque(closed_initial);
    let m::Expr::Opaque {
        text: closed_text,
        reads: closed_reads,
    } = closed_tail
    else {
        panic!("cutoff tail is opaque: {closed_tail:#?}");
    };
    assert!(closed_text.contains("needsReview(record)"), "{closed_text}");
    assert!(
        closed_reads.is_empty(),
        "a child cut off at depth 24 must not re-enter read collection: {closed_reads:#?}"
    );
    let mut tempting = BTreeMap::new();
    tempting.insert("needsReview(record)".into(), json!(true));
    assert_eq!(
        settle(access(&closed_model), &BTreeMap::new(), &tempting).get(&closed_guard.id),
        Some(&json!(false)),
        "the outer false stays false when the cutoff tail is unknown"
    );
}

#[test]
fn warm_extract_matches_cold_after_a_marker_inside_the_branch() {
    let dir = tempfile::tempdir().expect("temp project");
    let root = dir.path();
    fs::write(root.join("Access.tsx"), public_bytes()).expect("entry");
    let entries = [std::path::PathBuf::from("Access.tsx")];
    let cold = extract_entries(root, &entries).expect("cold");
    let mut cache = ParseCache::default();
    let mut previous = WatchedEntries::default();
    let (seed, _) = extract_entries_watched(root, &entries, &mut cache, true, &mut previous, &[])
        .expect("seed");
    assert_eq!(seed, cold, "cold start and a fresh watched extract differ");

    let updated = public_source().replace(">Continue<", ">Continue marked<");
    assert_ne!(updated, public_source());
    fs::write(root.join("Access.tsx"), &updated).expect("save");
    let (warm, _) = extract_entries_watched(
        root,
        &entries,
        &mut cache,
        false,
        &mut previous,
        &["Access.tsx".into()],
    )
    .expect("warm");
    let cold_after = extract_entries(root, &entries).expect("cold after");
    assert_eq!(
        warm, cold_after,
        "warm and cold disagree after the branch edit"
    );
    let form = arm(branch(&access(&warm).root), &m::Match::Otherwise);
    assert!(
        texts(form)
            .iter()
            .any(|text| text.contains("Continue marked"))
    );
    assert!(!texts(form).iter().any(|text| text == "Continue"));
}

fn guard_source(guard_expr: &str) -> String {
    format!(
        "import {{ needsReview }} from 'outside-policy';\n\nexport default function Access({{ record }}: {{ record: object | null }}) {{\n  const needsPrompt = {guard_expr};\n  return <main>{{needsPrompt ? <p>Review profile</p> : <form><label>Email address<input type=\"email\" /></label><button type=\"submit\">Continue</button></form>}}</main>;\n}}\n"
    )
}

fn literal_guard(guard_expr: &str) -> String {
    format!(
        "import {{ needsReview }} from 'outside-policy';\n\nexport default function Access({{ record }}: {{ record: object | null }}) {{\n  const needsPrompt = {guard_expr};\n  return <main>{{needsPrompt ? <p>Review profile</p> : <p>Form</p>}}</main>;\n}}\n"
    )
}

fn props_guard(guard_expr: &str) -> String {
    format!(
        "import {{ hidden, needsReview }} from 'outside-policy';\n\nexport default function Access({{ ready, flag, record }}: {{ ready: boolean, flag: boolean, record: object | null }}) {{\n  const needsPrompt = {guard_expr};\n  return <main>{{needsPrompt ? <p>Review profile</p> : <p>Form</p>}}</main>;\n}}\n"
    )
}

fn wrap_call(binaries: usize) -> String {
    let mut nested = "needsReview(record)".to_string();
    for _ in 1..binaries {
        nested = format!("true && ({nested})");
    }
    format!("false && ({nested})")
}

fn is_slot(expr: &m::Expr, id: &str) -> bool {
    matches!(expr, m::Expr::Slot { slot, path } if slot == id && path.is_empty())
}

fn spine_opaque(expr: &m::Expr) -> &m::Expr {
    match expr {
        m::Expr::Binary { right, .. } => spine_opaque(right),
        other => other,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Slot,
    Null,
}

fn comparison(expr: &m::Expr) -> (&str, Side, Side) {
    let m::Expr::Binary {
        operator,
        left,
        right,
    } = expr
    else {
        panic!("expected comparison, got {expr:#?}");
    };
    (operator.as_str(), side(left), side(right))
}

fn side(expr: &m::Expr) -> Side {
    match expr {
        m::Expr::Literal { value } if value.is_null() => Side::Null,
        m::Expr::Slot { .. } => Side::Slot,
        other => panic!("unexpected comparison operand: {other:#?}"),
    }
}

fn left_is_null(expr: &m::Expr) -> bool {
    matches!(
        expr,
        m::Expr::Binary { left, .. } if matches!(left.as_ref(), m::Expr::Literal { value } if value.is_null())
    )
}

fn branch(root: &m::Node) -> &m::Branch {
    fn find(node: &m::Node) -> Option<&m::Branch> {
        if let m::Node::Branch(branch) = node {
            return Some(branch);
        }
        node.children().into_iter().find_map(find)
    }
    find(root).expect("branch")
}

fn arm<'a>(branch: &'a m::Branch, when: &m::Match) -> &'a m::Node {
    let arm = branch
        .arms
        .iter()
        .find(|arm| &arm.when == when)
        .unwrap_or_else(|| panic!("missing arm {when:?}"));
    assert_eq!(arm.children.len(), 1, "{when:?}");
    &arm.children[0]
}

fn walk(node: &m::Node, visit: &mut dyn FnMut(&m::Node)) {
    visit(node);
    for child in node.children() {
        walk(child, visit);
    }
}

fn texts(node: &m::Node) -> Vec<String> {
    let mut out = Vec::new();
    walk(node, &mut |current| {
        if let m::Node::Text(text) = current {
            for part in &text.parts {
                if let m::Expr::Literal { value } = part
                    && let Some(text) = value.as_str()
                {
                    out.push(text.to_string());
                }
            }
        }
    });
    out
}

fn has_control(node: &m::Node, tag: &str, input_type: &str) -> bool {
    let mut found = false;
    walk(node, &mut |current| {
        if let m::Node::Element(element) = current
            && element.tag == tag
            && matches!(
                element.props.get("type"),
                Some(m::Expr::Literal { value }) if value == input_type
            )
        {
            found = true;
        }
    });
    found
}

/// Same slot order as the mounted model: explicit values, then a known initial.
/// Short-circuit operands are read only when an earlier operand decides they are reachable.
fn settle(
    component: &m::Component,
    explicit: &BTreeMap<String, Value>,
    expressions: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let mut known = BTreeMap::new();
    for slot in &component.slots {
        if let Some(value) = explicit.get(&slot.id) {
            known.insert(slot.id.clone(), value.clone());
            continue;
        }
        if let Some(initial) = &slot.initial
            && let Some(value) = reduce(initial, &known, expressions)
        {
            known.insert(slot.id.clone(), value);
        }
    }
    known
}

fn reduce(
    expr: &m::Expr,
    slots: &BTreeMap<String, Value>,
    expressions: &BTreeMap<String, Value>,
) -> Option<Value> {
    match expr {
        m::Expr::Literal { value } => Some(value.clone()),
        m::Expr::Slot { slot, path } => lookup(slots.get(slot)?, path),
        m::Expr::Opaque { text, .. } => expressions.get(text).cloned(),
        m::Expr::Unary { operator, value } if operator == "!" => {
            Some(json!(!truthy(&reduce(value, slots, expressions)?)))
        }
        m::Expr::Binary {
            operator,
            left,
            right,
        } => match operator.as_str() {
            "&&" => {
                let left = reduce(left, slots, expressions)?;
                if !truthy(&left) {
                    Some(left)
                } else {
                    reduce(right, slots, expressions)
                }
            }
            "||" => {
                let left = reduce(left, slots, expressions)?;
                if truthy(&left) {
                    Some(left)
                } else {
                    reduce(right, slots, expressions)
                }
            }
            "??" => {
                let left = reduce(left, slots, expressions)?;
                if left.is_null() {
                    reduce(right, slots, expressions)
                } else {
                    Some(left)
                }
            }
            "===" | "!==" => {
                let left = reduce(left, slots, expressions)?;
                let right = reduce(right, slots, expressions)?;
                let same = left == right;
                Some(json!(if operator == "===" { same } else { !same }))
            }
            _ => None,
        },
        _ => None,
    }
}

fn lookup(mut value: &Value, path: &[String]) -> Option<Value> {
    for key in path {
        value = value.as_object()?.get(key)?;
    }
    Some(value.clone())
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|value| value != 0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}
