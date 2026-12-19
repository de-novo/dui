use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, ExpandedModel, InputValues, expand_model};
use dui_lang_typescript::extract;
use serde_json::Value;
use std::{fs, path::Path};

/// The wrapper shape shadcn-generated projects use: local pure components forward every prop
/// into the primitive parts, so the open state reaches the root only through a rest spread.
const SOURCE: &str = r#"
import {useState} from 'react';
import * as SheetPrimitive from '@radix-ui/react-dialog';

function Sheet({...props}: any) {
  return <SheetPrimitive.Root data-slot="sheet" {...props} />;
}
function SheetPortal({...props}: any) {
  return <SheetPrimitive.Portal data-slot="sheet-portal" {...props} />;
}
function SheetOverlay({...props}: any) {
  return <SheetPrimitive.Overlay data-slot="sheet-overlay" {...props} />;
}
function SheetContent({children, ...props}: any) {
  return <SheetPortal>
    <SheetOverlay />
    <SheetPrimitive.Content data-slot="sheet-content" {...props}>{children}</SheetPrimitive.Content>
  </SheetPortal>;
}
function ForcedContent({children, ...props}: any) {
  return <SheetPrimitive.Content forceMount {...props}>{children}</SheetPrimitive.Content>;
}
function PortalForcedContent({children, ...props}: any) {
  return <SheetPrimitive.Portal forceMount>
    <SheetPrimitive.Overlay />
    <SheetPrimitive.Content {...props}>{children}</SheetPrimitive.Content>
  </SheetPrimitive.Portal>;
}
export function Closed() {
  const [open, setOpen] = useState(false);
  return <Sheet open={open} onOpenChange={setOpen}><SheetContent><p>Closed copy</p></SheetContent></Sheet>;
}
export function Open() {
  const [open, setOpen] = useState(true);
  return <Sheet open={open} onOpenChange={setOpen}><SheetContent><p>Open copy</p></SheetContent></Sheet>;
}
export function NonModal() {
  const [open, setOpen] = useState(true);
  return <Sheet open={open} modal={false} onOpenChange={setOpen}><SheetContent><p>Non-modal copy</p></SheetContent></Sheet>;
}
export function Uncontrolled() {
  return <Sheet><SheetContent><p>Uncontrolled copy</p></SheetContent></Sheet>;
}
export function InitiallyOpen() {
  return <Sheet defaultOpen><SheetContent><p>Initially open copy</p></SheetContent></Sheet>;
}
export function Unknown({open}: any) {
  return <Sheet open={open}><SheetContent><p>Unknown copy</p></SheetContent></Sheet>;
}
export function Forced() {
  const [open, setOpen] = useState(false);
  return <Sheet open={open} onOpenChange={setOpen}><ForcedContent><p>Forced copy</p></ForcedContent></Sheet>;
}
export function PortalForced() {
  const [open, setOpen] = useState(false);
  return <Sheet open={open} onOpenChange={setOpen}><PortalForcedContent><p>Portal-forced copy</p></PortalForcedContent></Sheet>;
}
"#;

fn fixture(version: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temporary fixture");
    if let Some(version) = version {
        let package = dir.path().join("node_modules/@radix-ui/react-dialog");
        fs::create_dir_all(&package).expect("package directory");
        fs::write(
            package.join("package.json"),
            format!(r#"{{"name":"@radix-ui/react-dialog","version":"{version}"}}"#),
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
fn closed_controlled_dialog_omits_overlay_and_content_until_open() {
    let dir = fixture(Some("1.1.15"));
    let model = model(dir.path());
    let closed = expand(&model, "Closed", InputValues::default());
    assert!(
        !expanded_text(&closed).contains("Closed copy"),
        "closed dialog content must not render"
    );
    assert!(
        !expanded_tags(&closed).iter().any(|tag| tag == "Overlay"),
        "closed dialog overlay must not render"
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
        expanded_tags(&open).iter().any(|tag| tag == "Overlay"),
        "the open state renders the overlay"
    );
    assert!(
        !expanded_tags(&open).iter().any(|tag| tag == "Root"),
        "Root is documented not to render its own HTML element"
    );
}

#[test]
fn proven_open_and_uncontrolled_defaults_follow_the_documented_initial_state() {
    let dir = fixture(Some("1.1.15"));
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
    let dir = fixture(Some("1.1.15"));
    let model = model(dir.path());
    let unknown = expand(&model, "Unknown", InputValues::default());
    assert!(
        unknown.report.placeholders > 0,
        "unknown open state must produce a labelled placeholder"
    );
    assert!(!expanded_text(&unknown).contains("Unknown copy"));
}

#[test]
fn non_modal_open_dialog_omits_only_the_overlay() {
    let dir = fixture(Some("1.1.15"));
    let model = model(dir.path());
    let expanded = expand(&model, "NonModal", InputValues::default());
    let tags = expanded_tags(&expanded);
    assert!(
        expanded_text(&expanded).contains("Non-modal copy"),
        "a non-modal open dialog still renders its content"
    );
    assert!(
        tags.iter().any(|tag| tag == "Content"),
        "a non-modal open dialog still renders its content host"
    );
    assert!(
        !tags.iter().any(|tag| tag == "Overlay"),
        "the overlay is documented not to render for a non-modal dialog"
    );
}

#[test]
fn force_mount_overrides_the_closed_state() {
    let dir = fixture(Some("1.1.15"));
    let model = model(dir.path());
    let expanded = expand(&model, "Forced", InputValues::default());
    assert!(
        expanded_text(&expanded).contains("Forced copy"),
        "forceMount content outside a portal stays mounted while closed"
    );
    assert!(
        expanded_tags(&expanded).iter().any(|tag| tag == "Content"),
        "forceMount content outside a portal stays mounted while closed"
    );
}

#[test]
fn portal_force_mount_is_inherited_by_overlay_and_content() {
    let dir = fixture(Some("1.1.15"));
    let model = model(dir.path());
    let expanded = expand(&model, "PortalForced", InputValues::default());
    let tags = expanded_tags(&expanded);
    assert!(
        expanded_text(&expanded).contains("Portal-forced copy"),
        "a forced portal keeps its parts mounted while closed"
    );
    assert!(
        tags.iter().any(|tag| tag == "Content"),
        "content inherits the portal forceMount value as its default"
    );
    assert!(
        tags.iter().any(|tag| tag == "Overlay"),
        "overlay inherits the portal forceMount value as its default"
    );
}

#[test]
fn missing_and_out_of_range_packages_keep_external_elements() {
    for version in [None, Some("0.9.0"), Some("2.0.0")] {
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
fn umbrella_package_dialog_uses_the_same_versioned_rule() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let package = dir.path().join("node_modules/radix-ui");
    fs::create_dir_all(&package).expect("package directory");
    fs::write(
        package.join("package.json"),
        r#"{"name":"radix-ui","version":"1.8.1"}"#,
    )
    .expect("package manifest");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {useState} from 'react';
import {Dialog as SheetPrimitive} from 'radix-ui';

function Sheet({...props}: any) {
  return <SheetPrimitive.Root {...props} />;
}
function SheetContent({children, ...props}: any) {
  return <SheetPrimitive.Portal>
    <SheetPrimitive.Overlay />
    <SheetPrimitive.Content {...props}>{children}</SheetPrimitive.Content>
  </SheetPrimitive.Portal>;
}
export default function App() {
  const [open, setOpen] = useState(false);
  return <Sheet open={open} onOpenChange={setOpen}><SheetContent><p>Umbrella copy</p></SheetContent></Sheet>;
}
"#,
    )
    .expect("entry");
    let model = model(dir.path());
    let closed = expand(&model, "App", InputValues::default());
    assert!(
        !expanded_text(&closed).contains("Umbrella copy"),
        "closed umbrella dialog content must not render"
    );

    let mut values = InputValues::default();
    values
        .slots
        .insert(slot_id(&model, "App", "open"), Value::Bool(true));
    let open = expand(&model, "App", values);
    assert!(
        expanded_text(&open).contains("Umbrella copy"),
        "selecting the open state slot must render the umbrella dialog"
    );
}
