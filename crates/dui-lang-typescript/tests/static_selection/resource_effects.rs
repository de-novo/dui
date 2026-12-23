//! Effects that load a resource and report how it ended.

use super::{slot, write};
use dui_lang_typescript::extract;
use serde_json::Value;
use std::path::Path;

fn resource_fixture(extra: &str) -> String {
    format!(
        r#"
import {{ useEffect, useRef, useState }} from "react";
const SCRIPT_URL = "https://assets.example.test/check.js";
function loadScript() {{
  let promise: Promise<void> | null = null;
  return promise ?? (promise = new Promise((resolve, reject) => {{
    const element = document.createElement("script");
    element.src = SCRIPT_URL;
    element.addEventListener("load", () => resolve());
    element.addEventListener("error", () => reject(new Error("load")));
    document.head.appendChild(element);
  }}));
}}
function useBag(input: {{ enabled: boolean }}) {{
  const {{ enabled }} = input;
  const [message, setMessageState] = useState<string | null>(null);
  const [ready, setReadyState] = useState(false);
  const setError = (value: string | null) => {{
    setMessageState(value);
  }};
  return {{ message, ready, enabled, setError, setReady: setReadyState }};
}}
function Loader(props: {{ onError: () => void; onReady: () => void }}) {{
  const callbacks = useRef({{ onError: props.onError }});
  useEffect(() => {{
    loadScript().then(() => props.onReady()).catch(() => {{
      callbacks.current.onError();
    }});
  }}, [props.onError]);
  return null;
}}
export function Page() {{
  const bag = useBag({{ enabled: true }});
  return <section>{{bag.enabled ? <Loader onReady={{() => bag.setReady(true)}} onError={{() => {{ bag.setError("security check failed"); }}}} /> : null}}<p>{{bag.message}}</p></section>;
}}
{extra}
"#
    )
}

#[test]
fn settled_resource_error_effect_reaches_parent_record_state() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("Page.tsx"), resource_fixture(""));
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let bag = slot(&model, "Page", "bag");
    let initial = serde_json::to_value(&bag.initial).expect("initial json");
    assert!(
        initial.to_string().contains("enabled"),
        "hook input dataflow must retain the returned input field: {initial}"
    );
    let first_visit = bag
        .first_visit
        .as_ref()
        .expect("resource failure must produce a settled first visit");
    let json = serde_json::to_value(first_visit).expect("json");
    let text = json.to_string();
    assert!(
        text.contains("resourceAvailability"),
        "settled value must be keyed by the resource environment fact: {text}"
    );
    assert!(
        text.contains("security check failed"),
        "settled value must contain the parent setter argument: {text}"
    );
    assert!(
        text.contains("https://assets.example.test/check.js"),
        "settled value must use the exact script URL: {text}"
    );
}

#[test]
fn resource_effect_dynamic_url_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace(
        "element.src = SCRIPT_URL;",
        "element.src = `${SCRIPT_URL}?v=${Math.random()}`;",
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "a dynamic resource URL must stay unknown"
    );
}

#[test]
fn resource_effect_multiple_instances_stay_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace(
        "<Loader onReady={() => bag.setReady(true)} onError={() => { bag.setError(\"security check failed\"); }} />",
        "<><Loader onReady={() => bag.setReady(true)} onError={() => { bag.setError(\"security check failed\"); }} /><Loader onReady={() => bag.setReady(true)} onError={() => { bag.setError(\"security check failed\"); }} /></>",
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "competing instances must not pick an arbitrary callback"
    );
}

#[test]
fn settled_resource_error_effect_accepts_a_direct_prop_callback() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace("callbacks.current.onError();", "props.onError();");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_some(),
        "a direct zero-argument callback prop continuation must settle"
    );
}

#[test]
fn resource_effect_parent_write_bound_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let repeated = (0..9)
        .map(|_| "bag.setError(\"security check failed\");")
        .collect::<Vec<_>>()
        .join("\n        ");
    let source = resource_fixture("").replace(
        "bag.setError(\"security check failed\")",
        repeated.trim_end_matches(';'),
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "more than eight parent writes are outside the documented bound"
    );
}

#[test]
fn settled_resource_load_effect_uses_the_then_continuation_when_proven() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("Page.tsx"), resource_fixture(""));
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let first_visit = slot(&model, "Page", "bag")
        .first_visit
        .as_ref()
        .expect("settled first visit");
    let json = serde_json::to_value(first_visit).expect("json");
    let ready = json
        .pointer("/consequent/alternate/fields/ready/value")
        .and_then(Value::as_bool);
    assert_eq!(
        ready,
        Some(true),
        "a proven load listener must select the then continuation: {json}"
    );
}

#[test]
fn resource_effect_chain_link_bound_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let extra_links = ".then(() => undefined)".repeat(8);
    let source = resource_fixture("").replace(
        "loadScript().then(() => props.onReady())",
        &format!("loadScript(){extra_links}.then(() => props.onReady())"),
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "more than eight promise-chain links are outside the documented bound"
    );
}

#[test]
fn settled_resource_effect_accepts_empty_mount_dependencies() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace("[props.onError]", "[]");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_some(),
        "an empty dependency array is a mount-only effect"
    );
}

#[test]
fn resource_effect_without_dependencies_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace("\n  }, [props.onError]);", "\n  });");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "an effect without a dependency array is not mount-only"
    );
}

#[test]
fn settled_resource_effect_accepts_a_destructured_prop_callback() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("")
        .replace(
            "function Loader(props: { onError: () => void; onReady: () => void }) {",
            "function Loader({ onError, onReady }: { onError: () => void; onReady: () => void }) {",
        )
        .replace("props.onError", "onError")
        .replace("props.onReady", "onReady")
        .replace("callbacks.current.onError();", "onError();");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_some(),
        "a destructured zero-argument callback prop continuation must settle"
    );
}

#[test]
fn settled_resource_effect_accepts_a_direct_parent_state_setter() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("")
        .replace(
            "export function Page() {\n  const bag = useBag({ enabled: true });",
            "export function Page() {\n  const [direct, setDirect] = useState(false);\n  const bag = useBag({ enabled: true });",
        )
        .replace(
            "bag.setError(\"security check failed\");",
            "setDirect(true); bag.setError(\"security check failed\");",
        );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let direct = slot(&model, "Page", "direct");
    let json = serde_json::to_value(
        direct
            .first_visit
            .as_ref()
            .expect("direct setter must produce a first visit"),
    )
    .expect("json");
    assert!(
        json.to_string().contains("resourceAvailability"),
        "direct parent state must be keyed by the resource fact: {json}"
    );
}

#[test]
fn resource_effect_without_error_rejection_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace(
        "element.addEventListener(\"error\", () => reject(new Error(\"load\")));",
        "element.addEventListener(\"error\", () => undefined);",
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "without unconditional error rejection the resource outcome is unknown"
    );
}

#[test]
fn resource_effect_component_bound_leaves_effects_after_eight_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let mut props = String::new();
    let mut effects = String::new();
    let mut passed = String::new();
    for index in 0..9 {
        props.push_str(&format!("onError{index}: () => void; "));
        effects.push_str(&format!(
            "useEffect(() => {{ loadScript().catch(() => props.onError{index}()); }}, []);\n  "
        ));
        passed.push_str(&format!(
            "onError{index}={{() => bag.setError(\"error{index}\")}} "
        ));
    }
    let source = resource_fixture("")
        .replace(
            "function Loader(props: { onError: () => void; onReady: () => void }) {",
            &format!("function Loader(props: {{ {props}onError: () => void; onReady: () => void }}) {{\n  {effects}"),
        )
        .replace(
            "<Loader onReady={() => bag.setReady(true)}",
            &format!("<Loader {passed}onReady={{() => bag.setReady(true)}}"),
        );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let first_visit = slot(&model, "Page", "bag")
        .first_visit
        .as_ref()
        .expect("the first eight effects remain in the documented bound");
    let json = serde_json::to_value(first_visit).expect("json").to_string();
    assert!(
        json.contains("error0"),
        "first bounded effect settles: {json}"
    );
    assert!(
        !json.contains("error8"),
        "the ninth resource effect is outside the documented bound: {json}"
    );
}
