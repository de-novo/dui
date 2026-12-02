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
    let Some(Node::CreateElement(default)) = branch.arms[1].children.first() else {
        panic!("missing default host: {:?}", branch.arms[1].children)
    };
    assert!(matches!(
        &default.tag,
        Expr::Literal { value } if value.as_str() == Some("button")
    ));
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
