use dui_core::source_model::{Expr, Node, SourceModel};
use dui_lang_typescript::{ParseCache, extract, extract_incremental_watched};
use serde_json::json;
use std::{fs, path::Path};

const HOOK: &str = r#"import {useState as state, useEffect} from "react";
export function useDrawer(input: { remote: string }) {
  const [pending, setPending] = state(false);
  const [tab] = state<"first" | "last">("first");
  const [random] = state(loadValue());
  useEffect(() => { setPending(true) }, []);
  return {pending, selected: tab, remote: input.remote, random, setPending};
}"#;
const PAGE: &str = r#"import {useDrawer} from "./drawer";
export function Page({input}) {
  const bag = useDrawer(input);
  if (bag.pending) return <p>Waiting</p>;
  return <main><input />{bag.selected}</main>;
}"#;

fn initial(model: &SourceModel) -> Option<&Expr> {
    let page = model
        .components
        .iter()
        .find(|c| c.name == "Page")
        .expect("Page");
    page.slots
        .iter()
        .find(|s| s.name == "bag")
        .and_then(|s| s.initial.as_ref())
}

#[test]
fn project_hook_returns_independently_proven_state_fields() {
    let root = tempfile::tempdir().expect("fixture");
    let page = Path::new("page.tsx");
    fs::write(root.path().join(page), PAGE).expect("page");
    let hook = root.path().join("drawer.ts");
    fs::write(&hook, HOOK).expect("hook");
    let mut cache = ParseCache::default();
    let (model, _) =
        extract_incremental_watched(root.path(), page, &mut cache, true).expect("model");
    let Some(Expr::Record { fields, .. }) = initial(&model) else {
        panic!("state record");
    };
    assert_eq!(fields.len(), 2);
    assert_eq!(
        fields.get("pending"),
        Some(&Expr::Literal {
            value: json!(false)
        })
    );
    assert_eq!(
        fields.get("selected"),
        Some(&Expr::Literal {
            value: json!("first")
        })
    );
    let page_component = model
        .components
        .iter()
        .find(|c| c.name == "Page")
        .expect("Page");
    let Node::Branch(branch) = &page_component.root else {
        panic!("actual guard")
    };
    assert!(
        matches!(&branch.on, Expr::Slot {slot, path} if slot.ends_with(".bag") && path == &["pending"])
    );
    fs::write(&hook, HOOK.replace("state(false)", "state(true)")).expect("edit");
    let (changed, _) =
        extract_incremental_watched(root.path(), page, &mut cache, false).expect("warm");
    assert_eq!(changed, extract(root.path(), page).expect("cold"));
    assert!(
        matches!(initial(&changed), Some(Expr::Record { fields, .. })
        if fields.get("pending")==Some(&Expr::Literal { value: json!(true) }))
    );
}

#[test]
fn an_unproven_hook_does_not_decide_a_branch() {
    let root = tempfile::tempdir().expect("fixture");
    for (hook, page) in [
        (
            HOOK.replace("function useDrawer", "async function useDrawer"),
            PAGE.to_owned(),
        ),
        (
            HOOK.replace(
                "const [pending",
                "if (input.remote) return { pending:true }; const [pending",
            ),
            PAGE.to_owned(),
        ),
        (
            HOOK.replace("random, setPending}", "random, setPending, ...input}"),
            PAGE.to_owned(),
        ),
        (
            HOOK.replace("from \"react\"", "from \"unrelated\""),
            PAGE.to_owned(),
        ),
        (
            HOOK.to_owned(),
            PAGE.replace("Page({input})", "Page({ input, useDrawer })"),
        ),
    ] {
        fs::write(root.path().join("drawer.ts"), hook).expect("hook");
        fs::write(root.path().join("page.tsx"), page).expect("page");
        let model = extract(root.path(), Path::new("page.tsx")).expect("model");
        assert!(!matches!(initial(&model), Some(Expr::Record { .. })));
    }
}

#[test]
fn destructured_hook_state_and_empty_object_values_first_render_are_proven() {
    let root = tempfile::tempdir().expect("fixture");
    fs::write(
        root.path().join("events.ts"),
        r#"import {useEffect,useRef,useState} from "react";
export function useStream() {
  const [progress] = useState({});
  const [live] = useState(null);
  return {progress, link: live};
}
export function useSettled(input) {
  const [shown] = useState(null);
  const ref = useRef(shown);
  ref.current = shown;
  useEffect(() => {}, [input]);
  return shown;
}"#,
    )
    .expect("hook");
    fs::write(
        root.path().join("page.tsx"),
        r#"import {useSettled,useStream} from "./events";
export function Page() {
  const {progress, link: live} = useStream();
  const link = useSettled(live);
  const items = Object.values(progress).slice(0, 3);
  if (items.length === 0 && link === null) return null;
  return <div>{items.length}</div>;
}"#,
    )
    .expect("page");
    let model = extract(root.path(), Path::new("page.tsx")).expect("model");
    let page = model
        .components
        .iter()
        .find(|c| c.name == "Page")
        .expect("Page");
    let initial = |name| {
        page.slots
            .iter()
            .find(|s| s.name == name)
            .and_then(|s| s.initial.as_ref())
            .cloned()
    };
    assert_eq!(
        initial("progress"),
        Some(Expr::Literal { value: json!({}) })
    );
    assert_eq!(initial("live"), Some(Expr::Literal { value: json!(null) }));
    assert_eq!(initial("link"), Some(Expr::Literal { value: json!(null) }));
    assert_eq!(initial("items"), Some(Expr::Literal { value: json!([]) }));
}
