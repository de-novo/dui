use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::{fs, path::Path};

fn write(dir: &Path, rel: &str, text: &str) {
    if let Some(parent) = dir.join(rel).parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(dir.join(rel), text).expect("write");
}

fn opaque_exprs<'a>(value: &'a serde_json::Value, out: &mut Vec<&'a serde_json::Value>) {
    if let Some(object) = value.as_object() {
        if object.get("kind").and_then(serde_json::Value::as_str) == Some("opaque") {
            out.push(value);
        }
        for child in object.values() {
            opaque_exprs(child, out);
        }
    }
    if let Some(items) = value.as_array() {
        for child in items {
            opaque_exprs(child, out);
        }
    }
}

#[test]
fn substituted_class_helper_opaque_reads_stay_read_leaves() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
function helper(value: string | undefined): string {
  return String(value);
}
export default function App({ className }: { className?: string }) {
  return <main className={helper(className ?? "fallback")} />;
}
"#,
    );

    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid source model");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App component");
    let root = serde_json::to_value(&app.root).expect("root json");
    let mut opaque = Vec::new();
    opaque_exprs(&root, &mut opaque);
    let class_opaque = opaque
        .iter()
        .find(|expr| expr.get("text").and_then(serde_json::Value::as_str) == Some("String(value)"))
        .expect("substituted helper opaque");
    let reads = class_opaque
        .get("reads")
        .and_then(serde_json::Value::as_array)
        .expect("opaque reads");
    assert!(!reads.is_empty(), "opaque input evidence is retained");
    assert!(
        reads.iter().all(|read| matches!(
            read.get("kind").and_then(serde_json::Value::as_str),
            Some("slot" | "item" | "binding")
        )),
        "opaque reads must be read leaves: {reads:#?}"
    );
    assert!(
        reads.iter().any(|read| {
            read.get("kind").and_then(serde_json::Value::as_str) == Some("slot")
                && read
                    .get("slot")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|slot| slot.ends_with("#App.className"))
        }),
        "the substituted className slot read is retained: {reads:#?}"
    );
}
