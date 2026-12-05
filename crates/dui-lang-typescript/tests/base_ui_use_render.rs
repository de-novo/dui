//! Versioned rendering rule for Base UI's render-delegation helper.
use dui_core::source_model::{Expr, Match, Node};
use dui_lang_typescript::extract;
use std::{fs, path::Path};

fn fixture(version: Option<&str>, source: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let root = dir.path();
    if let Some(version) = version {
        let package = root.join("node_modules/@base-ui/react");
        fs::create_dir_all(&package).expect("package directory");
        fs::write(
            package.join("package.json"),
            format!(r#"{{"name":"@base-ui/react","version":"{version}"}}"#),
        )
        .expect("package manifest");
    }
    fs::write(root.join("Button.tsx"), source).expect("write entry");
    dir
}

fn find_component<'a>(
    model: &'a dui_core::source_model::SourceModel,
    name: &str,
) -> &'a dui_core::source_model::Component {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .expect("component")
}

#[test]
fn use_render_without_render_falls_back_to_the_default_host() {
    let dir = fixture(
        Some("1.9.0"),
        r#"
import {useRender} from '@base-ui/react/use-render';
export type ButtonProps = { render?: any; type?: string; children?: any };
export function Button({render, type = 'button', children}: ButtonProps) {
  const element = useRender({
    defaultTagName: 'button',
    render,
    props: {type, children}
  });
  return element;
}
"#,
    );
    let model = extract(dir.path(), Path::new("Button.tsx")).expect("extract");
    let button = find_component(&model, "Button");
    let Node::Branch(branch) = &button.root else {
        panic!("useRender should become a branch: {:?}", button.root)
    };
    assert!(matches!(
        branch.on,
        Expr::Slot { ref slot, ref path } if slot.ends_with(".render") && path.is_empty()
    ));
    assert!(matches!(branch.arms[0].when, Match::Truthy(true)));
    assert!(matches!(branch.arms[1].when, Match::Otherwise));
    let Some(Node::Element(default)) = branch.arms[1].children.first() else {
        panic!("missing default host: {:?}", branch.arms[1].children)
    };
    assert_eq!(default.tag, "button");
    assert!(default.props.contains_key("type"));
    assert!(default.props.contains_key("children"));
    assert!(
        button
            .slots
            .iter()
            .any(|slot| slot.name == "render" && slot.optional)
    );
}

#[test]
fn use_render_with_a_static_render_element_uses_that_element() {
    let dir = fixture(
        Some("1.9.0"),
        r#"
import {useRender} from '@base-ui/react/use-render';
export function Strong() {
  return useRender({
    defaultTagName: 'button',
    render: <strong data-rendered="yes" />,
    props: {}
  });
}
"#,
    );
    let model = extract(dir.path(), Path::new("Button.tsx")).expect("extract");
    let strong = find_component(&model, "Strong");
    let Node::Branch(branch) = &strong.root else {
        panic!("useRender should become a branch")
    };
    assert!(matches!(
        branch.arms[0].children.first(),
        Some(Node::Element(element)) if element.tag == "strong"
    ));
}

#[test]
fn installed_use_render_implementation_keeps_the_package_semantic_binding() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let root = dir.path();
    let package = root.join("node_modules/@base-ui/react");
    fs::create_dir_all(package.join("dist")).expect("package dist");
    fs::write(
        package.join("package.json"),
        r#"{"name":"@base-ui/react","version":"1.9.0","exports":{"./use-render":"./dist/use-render.mjs"}}"#,
    )
    .expect("package manifest");
    fs::write(
        package.join("dist/use-render.mjs"),
        "export function useRender() { return null; }
",
    )
    .expect("package implementation");
    fs::write(
        root.join("Button.tsx"),
        r#"
import {useRender} from '@base-ui/react/use-render';
export function Button({render, children}: any) {
  const element = useRender({defaultTagName: 'button', render, props: {children}});
  return element;
}
"#,
    )
    .expect("write entry");
    let model = extract(root, Path::new("Button.tsx")).expect("extract");
    let button = find_component(&model, "Button");
    assert!(
        matches!(button.root, Node::Branch(_)),
        "the installed implementation must not hide the documented package binding: {:?}",
        button.root
    );
    dui_core::source_model::validate(&model).expect("source model validator");
}

#[test]
fn missing_or_out_of_range_packages_keep_the_call_opaque() {
    let source = r#"
import {useRender} from '@base-ui/react/use-render';
export function Button({render, children}: any) {
  const element = useRender({defaultTagName: 'button', render, props: {children}});
  return element;
}
"#;
    for version in [None, Some("1.8.0"), Some("2.0.0")] {
        let dir = fixture(version, source);
        let model = extract(dir.path(), Path::new("Button.tsx")).expect("extract");
        let button = find_component(&model, "Button");
        assert!(
            matches!(button.root, Node::Text(_)),
            "version {version:?} should not activate the rule: {:?}",
            button.root
        );
    }
}

#[test]
fn default_host_keeps_an_unproven_class_input_visible() {
    let dir = fixture(
        Some("1.9.0"),
        r#"
import {useRender} from '@base-ui/react/use-render';
export function Button({className, children}: any) {
  return useRender({defaultTagName: 'button', props: {className, children}});
}
"#,
    );
    let model = extract(dir.path(), Path::new("Button.tsx")).expect("extract");
    let button = find_component(&model, "Button");
    let Node::Branch(branch) = &button.root else {
        panic!("useRender should become a branch")
    };
    let Some(Node::Element(default)) = branch.arms[1].children.first() else {
        panic!("missing default host: {:?}", branch.arms[1].children)
    };
    assert!(
        !default.unresolved_style.is_empty(),
        "unproven class input must be visible: {default:?}"
    );
}

#[test]
fn supplied_render_slot_delegates_props_for_expansion() {
    let dir = fixture(
        Some("1.9.0"),
        r#"
import {useRender} from '@base-ui/react/use-render';
export function Button({render, className, children}: any) {
  return useRender({defaultTagName: 'button', render, props: {className, children}});
}
"#,
    );
    let model = extract(dir.path(), Path::new("Button.tsx")).expect("extract");
    let button = find_component(&model, "Button");
    let Node::Branch(branch) = &button.root else {
        panic!("useRender should become a branch")
    };
    let Some(Node::CreateElement(rendered)) = branch.arms[0].children.first() else {
        panic!(
            "missing delegated render node: {:?}",
            branch.arms[0].children
        )
    };
    assert!(rendered.render_delegate);
    assert!(rendered.props.contains_key("className"));
    assert!(rendered.props.contains_key("children"));
}

#[test]
fn obora_button_shape_has_unique_node_ids() {
    let dir = fixture(
        Some("1.9.0"),
        r#"
import {useRender} from '@base-ui/react/use-render';
function buttonClass(className: string | undefined) {
  return ['obora-button', className].filter(Boolean).join(' ');
}
function ButtonLabel({children}: any) {
  return <span className="label">{children}</span>;
}
export function Button({render, className, children, ...rest}: any) {
  return useRender({
    defaultTagName: 'button',
    render,
    props: {
      ...rest,
      className: buttonClass(className),
      children: <ButtonLabel>{children}</ButtonLabel>,
    },
  });
}
"#,
    );
    let model = extract(dir.path(), Path::new("Button.tsx")).expect("extract");
    dui_core::source_model::validate(&model).expect("source model validator");
}

#[test]
fn pnpm_symlinked_package_is_accepted_inside_the_project_installation() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let root = dir.path();
    let real = root.join("node_modules/.pnpm/@base-ui+react@1.9.0/node_modules/@base-ui/react");
    fs::create_dir_all(&real).expect("real package");
    fs::write(
        real.join("package.json"),
        r#"{"name":"@base-ui/react","version":"1.9.0"}"#,
    )
    .expect("manifest");
    let link = root.join("node_modules/@base-ui/react");
    fs::create_dir_all(link.parent().expect("scope")).expect("scope");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, &link).expect("symlink");
    fs::write(
        root.join("Button.tsx"),
        r#"
import {useRender} from '@base-ui/react/use-render';
export function Button({children}: any) {
  return useRender({defaultTagName: 'button', props: {children}});
}
"#,
    )
    .expect("entry");
    let model = extract(root, Path::new("Button.tsx")).expect("extract");
    let button = find_component(&model, "Button");
    assert!(matches!(button.root, Node::Branch(_)));
}

#[test]
fn package_symlink_leaving_the_project_is_not_registry_evidence() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let root = dir.path();
    let outside = tempfile::tempdir().expect("outside package");
    let real = outside.path().join("react");
    fs::create_dir_all(&real).expect("real package");
    fs::write(
        real.join("package.json"),
        r#"{"name":"@base-ui/react","version":"1.9.0"}"#,
    )
    .expect("manifest");
    let link = root.join("node_modules/@base-ui/react");
    fs::create_dir_all(link.parent().expect("scope")).expect("scope");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, &link).expect("symlink");
    fs::write(
        root.join("Button.tsx"),
        r#"
import {useRender} from '@base-ui/react/use-render';
export function Button({children}: any) {
  return useRender({defaultTagName: 'button', props: {children}});
}
"#,
    )
    .expect("entry");
    let model = extract(root, Path::new("Button.tsx")).expect("extract");
    let button = find_component(&model, "Button");
    assert!(!matches!(button.root, Node::Branch(_)));
}
