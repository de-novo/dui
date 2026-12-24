//! Static records and arrays read by a key.

use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

#[test]
fn dynamic_keyed_lookup_is_modeled_across_props_derived_locals_and_loop_items() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"type RowProps = { id?: string; rows?: Record<string, string> };
function Row(props: RowProps) {
  const { id = "fallback", rows: rowsById = {} } = props;
  const row = rowsById[id];
  return <p>{row}</p>;
}
export default function Rows({ ids, rows }: { ids: string[]; rows: Record<string, string> }) {
  return <>{ids.map((id) => <Row key={id} id={id} rows={rows} />)}</>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let row = model
        .components
        .iter()
        .find(|component| component.name == "Row")
        .expect("Row");
    let slot = |name: &str| {
        row.slots
            .iter()
            .find(|slot| slot.name == name)
            .unwrap_or_else(|| panic!("missing Row slot {name}: {:#?}", row.slots))
    };
    assert!(
        matches!(slot("id").initial.as_ref(), Some(m::Expr::Literal { value }) if value == "fallback"),
        "props-object destructuring must preserve the source default: {:#?}",
        slot("id")
    );
    assert!(
        matches!(slot("rows").initial.as_ref(), Some(m::Expr::Literal { value }) if value.as_object().is_some_and(|object| object.is_empty())),
        "object source defaults must stay literal JSON rather than opaque text: {:#?}",
        slot("rows")
    );
    assert!(
        matches!(slot("rowsById").initial.as_ref(), Some(m::Expr::Slot { slot, path }) if slot.ends_with("#Row.rows") && path.is_empty()),
        "destructured aliases must read their source prop: {:#?}",
        slot("rowsById")
    );
    let initial = slot("row").initial.as_ref().expect("derived row initial");
    let m::Expr::Index { object, key } = initial else {
        panic!("rows[id] must become a keyed lookup: {initial:#?}")
    };
    assert!(
        matches!(object.as_ref(), m::Expr::Slot { slot, path } if slot.ends_with("#Row.rowsById") && path.is_empty()),
        "lookup object must be the destructured rows alias: {object:#?}"
    );
    assert!(
        matches!(key.as_ref(), m::Expr::Slot { slot, path } if slot.ends_with("#Row.id") && path.is_empty()),
        "lookup key must be the id prop value, not a literal path segment: {key:#?}"
    );
}

#[test]
fn imported_static_arrays_and_provider_children_stay_source_proven() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("data.ts"),
        r#"export const rows = [{ name: "Olivia", minutes: 7 * 2 }];"#,
    )
    .expect("data");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { rows } from "./data";
function TooltipProvider({ delay = 0, ...props }: any) {
  return <Primitive.Provider delay={delay} {...props} />;
}
export default function App() {
  return <TooltipProvider>{rows.map((row) => <p key={row.name}>{row.name}</p>)}</TooltipProvider>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Instance(instance) = &app.root else {
        panic!("provider instance missing: {:#?}", app.root)
    };
    let provider = model
        .components
        .iter()
        .find(|component| component.name == "TooltipProvider")
        .expect("provider");
    assert!(
        provider.slots.iter().any(|slot| slot.name == "children"),
        "rest-forwarding provider must expose its children input: {:#?}",
        provider.slots
    );
    let mut stack = vec![&provider.root];
    let mut outlets = 0;
    while let Some(node) = stack.pop() {
        if matches!(node, m::Node::Outlet(outlet) if outlet.slot.ends_with("#TooltipProvider.children"))
        {
            outlets += 1;
        }
        stack.extend(node.children());
    }
    assert_eq!(
        outlets, 1,
        "self-closing provider must pass children through"
    );
    let list = instance
        .children
        .iter()
        .find_map(|node| match node {
            m::Node::List(list) => Some(list),
            _ => None,
        })
        .expect("rows list");
    assert!(
        matches!(&list.source, m::Expr::Literal { value } if value[0]["name"] == "Olivia" && value[0]["minutes"].as_f64() == Some(14.0)),
        "imported static rows must remain source literals: {:#?}",
        list.source
    );
}

#[test]
fn static_catalog_lookup_requires_locale_namespace_key_and_json_module() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("messages.json"),
        r#"{"empty":"Shelf is empty","greeting":"Hello {name}"}"#,
    )
    .expect("catalog");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import catalog from "./messages.json";
const locale = "en";
const namespace = "notes";
const resources = { en: { notes: catalog } };
function useNotes() {
  return { t: (key: string) => resources[locale][namespace][key] };
}
function useRuntime(locale: string) {
  return { t: (key: string) => resources[locale][namespace][key] };
}
function useFlat() {
  return { t: (key: string) => catalog[key] };
}
function useRequired() {
  const bundled = require("./messages.json");
  const locale = "en";
  const namespace = "notes";
  const resources = { en: { notes: bundled } };
  return { t: (key: string) => resources[locale][namespace][key] };
}
export function Shelf() {
  const { t } = useNotes();
  return <h1>{t("empty")}</h1>;
}
export function Runtime(props: { locale: string }) {
  const { t } = useRuntime(props.locale);
  return <h1>{t("empty")}</h1>;
}
export function Flat() {
  const { t } = useFlat();
  return <h1>{t("empty")}</h1>;
}
export function Required() {
  const { t } = useRequired();
  return <h1>{t("empty")}</h1>;
}
export function Interpolated() {
  const { t } = useNotes();
  return <h1>{t("greeting", { name: "Ada" })}</h1>;
}
export function Dynamic() {
  const locale = "en";
  const bundled = require(`./${locale}.json`);
  return <h1>{bundled.empty}</h1>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.message != "./messages.json"),
        "static json import must not be an unresolved module: {:?}",
        model.diagnostics
    );
    let text = |name: &str| {
        let component = model
            .components
            .iter()
            .find(|component| component.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        serde_json::to_string(&component.root).expect("tree")
    };
    let shelf = text("Shelf");
    assert!(
        shelf.contains("Shelf is empty"),
        "proven lookup must compile the catalog string: {shelf}"
    );
    let required = text("Required");
    assert!(
        required.contains("Shelf is empty"),
        "static require must compile the same catalog string: {required}"
    );
    for name in ["Runtime", "Flat", "Interpolated", "Dynamic"] {
        let tree = text(name);
        assert!(
            !tree.contains("Shelf is empty") && !tree.contains("Hello"),
            "{name} must stay unresolved: {tree}"
        );
    }
}

#[test]
fn empty_string_subscripts_use_index_expressions() {
    let dir = tempfile::tempdir().expect("temporary project");
    fs::write(
        dir.path().join("Settings.tsx"),
        r#"export default function Settings({fields}: {fields:any}) {
        const fallback = fields[""]; return <main>{fallback}{fields[""]}</main>;
    }"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("Settings.tsx")).expect("valid source model");
    let encoded = serde_json::to_value(&model.components).expect("model JSON");
    let component = &encoded[0];
    let fallback = component["slots"]
        .as_array()
        .expect("slots")
        .iter()
        .find(|slot| slot["name"] == "fallback")
        .expect("derived binding");
    assert_eq!(fallback["initial"]["kind"], "index");
    assert_eq!(fallback["initial"]["key"]["value"], "");
    let root = serde_json::to_string(&component["root"]).expect("render JSON");
    assert!(root.contains(r#""kind":"index""#));
}
