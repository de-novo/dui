//! How components are put together: wrappers, routes, outlets and render functions.

use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

#[test]
fn transparent_component_wrappers_preserve_component_functions() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { memo, forwardRef } from 'react'
import { observer } from 'mobx-react'
function Item({ label }: { label: string }) { return <strong>{label}</strong> }
const MemoizedItem = memo(Item)
const Forwarded = forwardRef((props: { label: string }, ref: any) => <p>{props.label}</p>)
const Observed = observer(function Observed() { return <MemoizedItem label="wrapped" /> })
export default function App() { return <section><Observed /><Forwarded label="forwarded" /></section> }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    for name in ["MemoizedItem", "Forwarded", "Observed"] {
        let component = model
            .components
            .iter()
            .find(|component| component.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert!(
            !matches!(component.root, m::Node::Placeholder(_)),
            "{name} must unwrap to a renderable component: {:#?}",
            component.root
        );
    }
}

#[test]
fn react_route_composition_preserves_keys_props_objects_and_exported_entries() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("organization.tsx"),
        r#"type Shared = { entityType: string } & ({ isTemporary: true; entityId?: string } | { isTemporary?: false; entityId: string });
function Boundary(props: Shared & { children?: any }) {
  if (!props.entityType) return null;
  return <>{props.children}</>;
}
function Row(props: { id: string; rows: Record<string, string> }) {
  if (!props.id || !props.rows[props.id]) return null;
  return <p>{props.rows[props.id]}</p>;
}
function Rows({ ids, rows }: { ids: string[]; rows: Record<string, string> }) {
  let entities: Record<string, string[]> = {};
  if (ids.length) {
    entities = { all: ids };
  }
  return <div>{ids.map((id, index) => <Row key={id} id={id} rows={rows} />)}</div>;
}
export function OrganizationScreen() {
  return <Boundary entityType="project" entityId="project-benchmark"><Rows ids={["a"]} rows={{ a: "Benchmark issue" }} /></Boundary>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("organization.tsx")).expect("extract");
    let boundary = model
        .components
        .iter()
        .find(|component| component.name == "Boundary")
        .expect("Boundary");
    assert!(
        boundary.slots.iter().any(|slot| slot.name == "entityId"),
        "union-intersection prop types must expose entityId: {:#?}",
        boundary.slots
    );
    assert!(
        matches!(&boundary.root, m::Node::Branch(branch) if matches!(&branch.arms[1].children[0], m::Node::Fragment(_))),
        "object-form props children must remain in the composition: {:#?}",
        boundary.root
    );
    let rows = model
        .components
        .iter()
        .find(|component| component.name == "Rows")
        .expect("Rows");
    assert!(
        !matches!(rows.root, m::Node::Placeholder(_)),
        "imperative non-return statements must not erase the render tree: {:#?}",
        rows.root
    );
    fn contains_placeholder(node: &m::Node) -> bool {
        match node {
            m::Node::Placeholder(_) => true,
            _ => node.children().into_iter().any(contains_placeholder),
        }
    }
    assert!(
        !contains_placeholder(&rows.root),
        "React keys are list metadata, not unsupported component props: {:#?}",
        rows.root
    );
    assert!(
        model
            .screens
            .iter()
            .any(|screen| screen.name == "OrganizationScreen"),
        "a single exported entry component becomes the explicit-entry screen: {:#?}",
        model.screens
    );
}

#[test]
fn render_prop_invocations_and_create_element_have_explicit_nodes() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import React from 'react'
function Frame({ children }: { children: any }) {
  return <>{typeof children === 'function' ? children({ filter: true }) : children}</>
}
function Dynamic({ as = 'div', children }: { as?: string; children?: any }) {
  const child = children
  return React.createElement(as, { className: 'box' }, child)
}
export default function App() {
  return <Frame>{({ filter }: { filter: boolean }) => <main>{filter && <Dynamic>Row</Dynamic>}</main>}</Frame>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let kinds = |component: &str| -> Vec<&'static str> {
        let component = model
            .components
            .iter()
            .find(|candidate| candidate.name == component)
            .unwrap_or_else(|| panic!("missing {component}"));
        let mut out = Vec::new();
        let mut stack = vec![&component.root];
        while let Some(node) = stack.pop() {
            out.push(match node {
                m::Node::RenderFunction(_) => "renderFunction",
                m::Node::Invoke(_) => "invoke",
                m::Node::CreateElement(_) => "createElement",
                m::Node::Fragment(_) => "fragment",
                m::Node::Element(_) => "element",
                m::Node::Layer(_) => "layer",
                m::Node::Instance(_) => "instance",
                m::Node::Text(_) => "text",
                m::Node::Branch(_) => "branch",
                m::Node::List(_) => "list",
                m::Node::Outlet(_) => "outlet",
                m::Node::Placeholder(_) => "placeholder",
            });
            stack.extend(node.children());
        }
        out
    };
    assert!(
        kinds("Frame").contains(&"invoke"),
        "Frame: {:?}",
        kinds("Frame")
    );
    assert!(
        kinds("App").contains(&"renderFunction"),
        "App: {:?}",
        kinds("App")
    );
    assert!(
        kinds("Dynamic").contains(&"createElement"),
        "Dynamic: {:?}",
        kinds("Dynamic")
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let mut stack = vec![&app.root];
    let mut found = false;
    while let Some(node) = stack.pop() {
        if let m::Node::RenderFunction(function) = node {
            found = function.parameters.iter().any(|parameter| {
                matches!(
                    parameter,
                    m::BindingPattern::Object { properties, .. } if properties.get("filter").is_some()
                )
            });
        }
        stack.extend(node.children());
    }
    assert!(
        found,
        "object render-prop parameter missing: {:#?}",
        app.root
    );
}

#[test]
fn table_render_inputs_lower_to_model_invocations() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { useTable, flexRender as draw } from '@tanstack/react-table'
const columns = [
  {
    accessorKey: 'name',
    header: 'User',
    cell: ({ row }: any) => <span>{row.original.name}</span>,
  },
]
function TableView({ table }: { table: any }) {
  return <table>
    <thead>{table.getHeaderGroups().map((headerGroup: any) => <tr key={headerGroup.id}>{headerGroup.headers.map((header: any) => <th key={header.id}>{header.isPlaceholder ? null : <table.FlexRender header={header} />}</th>)}</tr>)}</thead>
    <tbody>{table.getRowModel().rows.map((row: any) => <tr key={row.id}>{row.getVisibleCells().map((cell: any) => <td key={cell.id}>{draw(cell.column.columnDef.cell, cell.getContext())}</td>)}</tr>)}</tbody>
  </table>
}
export default function App({ rows }: { rows: any[] }) {
  const table = useTable({
    data: rows,
    columns,
    state: { pagination: { pageIndex: 0, pageSize: 10 } },
    getRowId: (row: any) => row.id,
  })
  return <TableView table={table} />
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("model validates");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let table = app
        .slots
        .iter()
        .find(|slot| slot.name == "table")
        .expect("table slot");
    let Some(m::Expr::Object { properties }) = &table.initial else {
        panic!(
            "table initial must be a modeled object: {:#?}; slot: {:#?}; diagnostics: {:#?}",
            table.initial, table, model.diagnostics
        )
    };
    let Some(m::Expr::Literal { value: columns }) = properties.get("columns") else {
        panic!("table columns must be literal column metadata")
    };
    assert_eq!(columns[0]["header"], "User");
    assert_eq!(columns[0]["headerNode"]["kind"], "renderFunction");
    assert_eq!(columns[0]["cellNode"]["kind"], "renderFunction");

    let view = model
        .components
        .iter()
        .find(|component| component.name == "TableView")
        .expect("TableView");
    let mut stack = vec![&view.root];
    let mut invocations = Vec::new();
    let mut flex_render_tags = 0;
    while let Some(node) = stack.pop() {
        match node {
            m::Node::Invoke(invoke) => invocations.push(invoke),
            m::Node::Element(element) if element.tag == "table.FlexRender" => {
                flex_render_tags += 1;
            }
            _ => {}
        }
        stack.extend(node.children());
    }
    assert_eq!(
        flex_render_tags, 0,
        "library render tags must not reach the model"
    );
    assert_eq!(
        invocations.len(),
        2,
        "header and cell inputs must invoke templates"
    );
    assert!(
        invocations.iter().any(|invoke| matches!(
            &invoke.callee,
            m::Expr::Item { path, .. } if path.last().is_some_and(|part| part == "headerNode")
        )),
        "missing header template invocation: {:#?}",
        invocations
    );
    assert!(
        invocations.iter().any(|invoke| matches!(
            &invoke.callee,
            m::Expr::Item { path, .. } if path.last().is_some_and(|part| part == "cellNode")
        )),
        "missing cell template invocation: {:#?}",
        invocations
    );
}

#[test]
fn react_suspense_is_transparent_to_its_children() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { Suspense } from 'react'
function UsersPage() { return <main>Users</main> }
export default function Page() {
  return <Suspense><UsersPage /></Suspense>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let page = model
        .components
        .iter()
        .find(|component| component.name == "Page")
        .expect("Page");
    let mut stack = vec![&page.root];
    let mut instances = 0;
    let mut suspense_elements = 0;
    while let Some(node) = stack.pop() {
        match node {
            m::Node::Instance(instance) if instance.component.ends_with("#UsersPage") => {
                instances += 1
            }
            m::Node::Element(element) if element.tag == "Suspense" => suspense_elements += 1,
            _ => {}
        }
        stack.extend(node.children());
    }
    assert_eq!(instances, 1, "Suspense must preserve the child instance");
    assert_eq!(
        suspense_elements, 0,
        "Suspense must not become a host element"
    );
}

#[test]
fn query_wrapper_results_keep_the_query_input_boundary() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("queries.ts"),
        r#"
import { useQuery as request } from '@tanstack/react-query'
export function useRows() { const limit = 10; return request({limit}) }
export function useCount() { return request({}).count }
"#,
    )
    .expect("queries");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import { useRows, useCount } from './queries'
export default function App() {
  const rows = useRows()
  const count = useCount()
  return <p>{count}</p>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let slots = &model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
        .slots;
    assert_eq!(
        slots.iter().find(|s| s.name == "rows").expect("rows").kind,
        m::SlotKind::Query
    );
    assert_eq!(
        slots
            .iter()
            .find(|s| s.name == "count")
            .expect("count")
            .kind,
        m::SlotKind::External
    );
}

#[test]
fn pure_memo_of_input_rows_keeps_the_fallback_and_data_dependency() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import { useMemo as memo } from 'react'
export default function App({rows}: {rows?: string[]}) {
  const data = memo(() => rows ?? [], [rows]);
  const computed = memo(() => external(rows), [rows]);
  return <ul>{data.map(row => <li>{row}</li>)}</ul>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let slots = &model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
        .slots;
    let data = slots.iter().find(|s| s.name == "data").expect("data");
    assert!(matches!(&data.initial,Some(m::Expr::Binary{operator,..}) if operator=="??"));
    assert!(
        slots
            .iter()
            .find(|s| s.name == "computed")
            .expect("computed")
            .initial
            .is_none()
    );
}

#[test]
fn shorthand_context_requires_a_react_factory_and_preserves_children() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("context.ts"),
        r#"import { createContext as make } from 'react'
export const Shared = make(null)"#,
    )
    .expect("context");
    fs::write(dir.path().join("App.tsx"), r#"import { Shared as Current } from './context'
import * as React from 'react'
import { createContext as other } from 'another-library'
const Local = React.createContext(null)
const Foreign = other(null)
export default function App() {
  return <Current value={unknown}><Local value={unknown}><main>Hello</main><Foreign /></Local></Current>
}"#).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Fragment(imported) = &app.root else {
        panic!("imported provider")
    };
    let m::Node::Fragment(local) = &imported.children[0] else {
        panic!("local provider")
    };
    assert!(matches!(&local.children[0], m::Node::Element(el) if el.tag == "main"));
    assert!(!matches!(&local.children[1], m::Node::Fragment(_)));
}

#[test]
fn resolved_router_outlet_remains_an_outlet_element() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let package = root.join("node_modules/react-router");
    fs::create_dir_all(&package).expect("package");
    fs::write(
        package.join("index.js"),
        r#"export { Outlet } from "./components.js";"#,
    )
    .expect("package index");
    fs::write(
        package.join("components.js"),
        r#"export function Outlet(props) { return null; }"#,
    )
    .expect("package component");
    fs::write(
        root.join("App.tsx"),
        r#"import { Outlet } from "react-router";
        export default function App() { return <main><Outlet /></main>; }"#,
    )
    .expect("component");
    let model = extract(root, Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    fn contains_outlet(node: &m::Node) -> bool {
        match node {
            m::Node::Element(element) => {
                element.tag == "Outlet" || element.children.iter().any(contains_outlet)
            }
            m::Node::Fragment(fragment) => fragment.children.iter().any(contains_outlet),
            m::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| arm.children.iter().any(contains_outlet)),
            _ => false,
        }
    }
    assert!(
        contains_outlet(&app.root),
        "a resolved router Outlet must remain the router outlet element, not a package invocation: {:#?}",
        app.root
    );
}
