use dui_lang_typescript::extract;
use std::{fs, path::Path};

fn write(root: &Path, name: &str, contents: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    fs::write(path, contents).expect("source");
}

fn model(root: &Path, entry: &str) -> dui_core::source_model::SourceModel {
    extract(root, Path::new(entry)).expect("extract")
}

fn ids(model: &dui_core::source_model::SourceModel) -> Vec<&str> {
    model.components.iter().map(|c| c.id.as_str()).collect()
}

#[test]
fn lowercase_binding_default_export_is_a_component_and_root_screen() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "const page = () => <main>Orders</main>; export default page;",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(ids(&model).contains(&"entry.tsx#page"), "{:?}", ids(&model));
    assert_eq!(model.screens.len(), 1);
    assert_eq!(model.screens[0].component, "entry.tsx#page");
}

#[test]
fn anonymous_function_and_arrow_defaults_have_stable_ids() {
    for source in [
        "export default function () { return <main>Anonymous</main>; }",
        "export default () => <main>Anonymous</main>;",
    ] {
        let root = tempfile::tempdir().expect("tempdir");
        write(root.path(), "entry.tsx", source);
        let model = model(root.path(), "entry.tsx");
        assert!(
            ids(&model).contains(&"entry.tsx#default"),
            "{source}: {:?}",
            ids(&model)
        );
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].component, "entry.tsx#default");
    }
}

#[test]
fn local_alias_default_export_keeps_lowercase_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "const page = () => <main>Alias</main>; export { page as default };",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(ids(&model).contains(&"entry.tsx#page"), "{:?}", ids(&model));
    assert_eq!(model.screens[0].component, "entry.tsx#page");
}

#[test]
fn default_reexport_chain_of_two_resolves_to_the_defining_module() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "target.tsx",
        "const page = () => <main>Target</main>; export default page;",
    );
    write(
        root.path(),
        "middle.tsx",
        "export { default } from './target';",
    );
    write(
        root.path(),
        "entry.tsx",
        "export { default } from './middle';",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(
        ids(&model).contains(&"target.tsx#page"),
        "{:?}",
        ids(&model)
    );
    assert_eq!(model.screens.len(), 1);
    assert_eq!(model.screens[0].component, "target.tsx#page");
}

#[test]
fn aliased_reexport_resolves_lowercase_named_export_across_files() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "target.tsx",
        "export const page = () => <main>Target</main>;",
    );
    write(
        root.path(),
        "entry.tsx",
        "export { page as default } from './target';",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(
        ids(&model).contains(&"target.tsx#page"),
        "{:?}",
        ids(&model)
    );
    assert_eq!(model.screens[0].component, "target.tsx#page");
}

#[test]
fn reexport_cycle_is_an_explicit_unresolved_diagnostic() {
    let root = tempfile::tempdir().expect("tempdir");
    write(root.path(), "one.tsx", "export { default } from './two';");
    write(
        root.path(),
        "entry.tsx",
        "export { default } from './one';\nexport { default as cycle } from './one';",
    );
    write(root.path(), "two.tsx", "export { default } from './one';");
    let model = model(root.path(), "entry.tsx");
    assert!(
        model.diagnostics.iter().any(|d| {
            d.code == "unresolved-default-export" && d.message.contains("re-export cycle")
        }),
        "{:?}",
        model.diagnostics
    );
}

#[test]
fn reexport_to_missing_file_is_an_explicit_unresolved_diagnostic() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "export { default } from './missing';",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(
        model.diagnostics.iter().any(|d| {
            d.code == "unresolved-default-export" && d.message.contains("could not be resolved")
        }),
        "{:?}",
        model.diagnostics
    );
}

#[test]
fn non_exported_lowercase_helpers_and_nonrenderable_defaults_stay_out() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "const helper = () => <main>helper</main>; export default { helper };",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(model.components.is_empty(), "{:?}", ids(&model));
    assert!(model.screens.is_empty());
}

#[test]
fn lowercase_higher_order_helper_default_is_not_a_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "const rowStyle = () => () => ({ color: 'red' }); export default rowStyle;",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(model.components.is_empty(), "{:?}", ids(&model));
    assert!(model.screens.is_empty());
}

#[test]
fn hook_tuple_default_with_a_function_element_is_not_a_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "export default function useDialogState() { const setOpen = () => {}; return [null, setOpen] as const; }",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(model.components.is_empty(), "{:?}", ids(&model));
    assert!(model.screens.is_empty());
}

#[test]
fn lowercase_default_returning_a_jsx_array_is_still_a_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "export default function page() { return [<main key=\"home\">Home</main>]; }",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(ids(&model).contains(&"entry.tsx#page"), "{:?}", ids(&model));
    assert_eq!(model.screens.len(), 1);
}

#[test]
fn anonymous_default_returning_a_function_is_not_a_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "export default () => () => <main>nested JSX is not the outer return</main>;",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(model.components.is_empty(), "{:?}", ids(&model));
    assert!(model.screens.is_empty());
}

#[test]
fn block_return_jsx_still_proves_a_lowercase_default_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "export default function page() { const empty = false; if (empty) { return null; } return <main>Orders</main>; }",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(ids(&model).contains(&"entry.tsx#page"), "{:?}", ids(&model));
    assert_eq!(model.screens.len(), 1);
}

#[test]
fn uppercase_nonrenderable_default_does_not_become_the_root_screen() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "export default function Helper() { return { helper: true }; }",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(
        ids(&model).contains(&"entry.tsx#Helper"),
        "{:?}",
        ids(&model)
    );
    assert!(model.screens.is_empty(), "{:?}", model.screens);
}

#[test]
fn lazy_route_follows_a_renderable_default_reexport() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        r#"import { createBrowserRouter } from "react-router";
createBrowserRouter([
  { path: "/orders", lazy: () => import("./routes/orders").then((m) => m) },
]);
"#,
    );
    write(
        root.path(),
        "routes/orders.tsx",
        "export { default } from './impl';",
    );
    write(
        root.path(),
        "routes/impl.tsx",
        "const orders = () => { return <main>Orders</main>; }; export default orders;",
    );
    let model = model(root.path(), "entry.tsx");
    let screen = model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some("/orders"))
        .expect("orders screen");
    assert_eq!(screen.component, "routes/impl.tsx#orders");
}

#[test]
fn lazy_route_rejects_a_nonrenderable_default_function_result() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        r#"import { createBrowserRouter } from "react-router";
createBrowserRouter([
  { path: "/style", lazy: () => import("./routes/style").then((m) => m) },
]);
"#,
    );
    write(
        root.path(),
        "routes/style.tsx",
        "const rowStyle = () => () => ({ color: 'red' }); export default rowStyle;",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(
        !model
            .screens
            .iter()
            .any(|screen| screen.route.as_deref() == Some("/style")),
        "{:?}",
        model.screens
    );
}

#[test]
fn lowercase_default_returning_an_object_expression_is_not_a_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        "const helper = () => ({ color: 'red' }); export default helper;",
    );
    let model = model(root.path(), "entry.tsx");
    assert!(model.components.is_empty(), "{:?}", ids(&model));
    assert!(model.screens.is_empty());
}

#[test]
fn redirect_only_lowercase_default_remains_a_route_component() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "entry.tsx",
        r#"declare function permanentRedirect(path: string): never;
export default function page() { permanentRedirect("/orders"); }"#,
    );
    let model = model(root.path(), "entry.tsx");
    assert!(ids(&model).contains(&"entry.tsx#page"), "{:?}", ids(&model));
    assert_eq!(model.screens.len(), 1);
}
