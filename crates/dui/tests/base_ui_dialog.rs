use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, ExpandedModel, InputValues, expand_model};
use dui_lang_typescript::extract;
use serde_json::Value;
use std::{fs, path::Path};

const SOURCE: &str = r#"
import {useState} from 'react';
import {Dialog as Primitive} from '@base-ui/react/dialog';

function Dialog({...props}: any) {
  return <Primitive.Root {...props} />;
}
function Content({children, ...props}: any) {
  return <Primitive.Portal>
    <Primitive.Backdrop />
    <Primitive.Popup {...props}>{children}</Primitive.Popup>
  </Primitive.Portal>;
}
export function Closed() {
  const [open, setOpen] = useState(false);
  return <Dialog open={open} onOpenChange={setOpen}><Content><p>Closed copy</p></Content></Dialog>;
}
export function Open() {
  const [open, setOpen] = useState(true);
  return <Dialog open={open} onOpenChange={setOpen}><Content><p>Open copy</p></Content></Dialog>;
}
export function Uncontrolled() {
  return <Dialog><Content><p>Uncontrolled copy</p></Content></Dialog>;
}
export function InitiallyOpen() {
  return <Dialog defaultOpen><Content><p>Initially open copy</p></Content></Dialog>;
}
export function Unknown({open}: any) {
  return <Dialog open={open}><Content><p>Unknown copy</p></Content></Dialog>;
}
"#;

fn fixture(version: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temporary fixture");
    if let Some(version) = version {
        let package = dir.path().join("node_modules/@base-ui/react");
        fs::create_dir_all(&package).expect("package directory");
        fs::write(
            package.join("package.json"),
            format!(r#"{{"name":"@base-ui/react","version":"{version}"}}"#),
        )
        .expect("package manifest");
    }
    fs::write(dir.path().join("App.tsx"), SOURCE).expect("entry");
    dir
}

fn model(dir: &Path) -> sm::SourceModel {
    let model = extract(dir, Path::new("App.tsx")).expect("extract");
    sm::validate(&model).expect("valid source model");
    model
}

fn component_id(model: &sm::SourceModel, name: &str) -> String {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("component {name}"))
        .id
        .clone()
}

fn expand(model: &sm::SourceModel, name: &str, values: InputValues) -> ExpandedModel {
    expand_model(
        model,
        &ExpandOptions {
            component: component_id(model, name),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand")
}

fn expanded_text(expanded: &ExpandedModel) -> String {
    serde_json::to_string(&expanded.model).expect("expanded json")
}

fn expanded_tags(expanded: &ExpandedModel) -> Vec<String> {
    fn visit(value: &Value, tags: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                if let Some(Value::String(tag)) = fields.get("tag") {
                    tags.push(tag.clone());
                }
                for child in fields.values() {
                    visit(child, tags);
                }
            }
            Value::Array(items) => {
                for item in items {
                    visit(item, tags);
                }
            }
            _ => {}
        }
    }
    let mut tags = Vec::new();
    visit(
        &serde_json::to_value(&expanded.model).expect("expanded json"),
        &mut tags,
    );
    tags
}

fn slot_id(model: &sm::SourceModel, component: &str, name: &str) -> String {
    model
        .components
        .iter()
        .find(|candidate| candidate.name == component)
        .and_then(|component| {
            component
                .slots
                .iter()
                .find(|slot| slot.name == name)
                .map(|slot| slot.id.clone())
        })
        .unwrap_or_else(|| panic!("slot {component}.{name}"))
}

#[test]
fn closed_controlled_dialog_omits_popup_until_the_open_slot_is_selected() {
    let dir = fixture(Some("1.9.0"));
    let model = model(dir.path());
    let closed = expand(&model, "Closed", InputValues::default());
    assert!(
        !expanded_text(&closed).contains("Closed copy"),
        "closed dialog content must not render"
    );

    let mut values = InputValues::default();
    values
        .slots
        .insert(slot_id(&model, "Closed", "open"), Value::Bool(true));
    let open = expand(&model, "Closed", values);
    assert!(
        expanded_text(&open).contains("Closed copy"),
        "selecting the ordinary open state slot must render the dialog"
    );
    assert!(
        !expanded_tags(&open).iter().any(|tag| tag == "Dialog.Root"),
        "Root is documented not to render its own HTML element"
    );
}

#[test]
fn proven_open_and_uncontrolled_defaults_follow_the_documented_initial_state() {
    let dir = fixture(Some("1.9.0"));
    let model = model(dir.path());
    assert!(expanded_text(&expand(&model, "Open", InputValues::default())).contains("Open copy"));
    assert!(
        !expanded_text(&expand(&model, "Uncontrolled", InputValues::default()))
            .contains("Uncontrolled copy"),
        "defaultOpen is documented as false when absent"
    );
    assert!(
        expanded_text(&expand(&model, "InitiallyOpen", InputValues::default()))
            .contains("Initially open copy"),
        "defaultOpen=true is the documented initially-open state"
    );
}

#[test]
fn unknown_open_state_is_labelled_instead_of_guessed() {
    let dir = fixture(Some("1.9.0"));
    let model = model(dir.path());
    let unknown = expand(&model, "Unknown", InputValues::default());
    assert!(
        unknown.report.placeholders > 0,
        "unknown open state must produce a labelled placeholder"
    );
    assert!(!expanded_text(&unknown).contains("Unknown copy"));
}

#[test]
fn missing_and_out_of_range_packages_keep_external_elements() {
    for version in [None, Some("1.8.0"), Some("2.0.0")] {
        let dir = fixture(version);
        let model = model(dir.path());
        let open = expand(&model, "Open", InputValues::default());
        assert!(
            expanded_text(&open).contains("Open copy"),
            "version {version:?} must keep today's external-element behaviour"
        );
    }
}

#[test]
fn direct_reexport_of_the_primitive_uses_the_same_versioned_rule() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let package = dir.path().join("node_modules/@base-ui/react");
    fs::create_dir_all(&package).expect("package directory");
    fs::write(
        package.join("package.json"),
        r#"{"name":"@base-ui/react","version":"1.9.0"}"#,
    )
    .expect("package manifest");
    fs::write(
        dir.path().join("primitive.tsx"),
        "export {Dialog as Primitive} from '@base-ui/react/dialog';",
    )
    .expect("barrel");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {Primitive} from './primitive';
export default function App() {
  return <Primitive.Root open={false}>
    <Primitive.Portal><Primitive.Popup><p>Re-exported copy</p></Primitive.Popup></Primitive.Portal>
  </Primitive.Root>;
}
"#,
    )
    .expect("entry");
    let model = model(dir.path());
    let expanded = expand(&model, "App", InputValues::default());
    assert!(!expanded_text(&expanded).contains("Re-exported copy"));
}
