use dui_core::source_model::{self as sm, Node};
use dui_expand::{ExpandOptions, InputValues, expand_model};
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect(path);
}

fn class_names(evidence: &sm::ElementClassEvidence) -> Vec<&str> {
    evidence
        .classes
        .iter()
        .map(|class| class.name.as_str())
        .collect()
}

#[test]
fn installed_package_component_expands_to_a_closed_element_tree() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    write(
        dir.path(),
        "node_modules/synthetic-ui/package.json",
        r#"{"name":"synthetic-ui","version":"1.0.0","exports":{".":"./dist/index.mjs"}}"#,
    );
    write(
        dir.path(),
        "node_modules/synthetic-ui/dist/index.mjs",
        "export { default as BadgeIcon } from './badge-icon.mjs';\n",
    );
    write(
        dir.path(),
        "node_modules/synthetic-ui/dist/badge-icon.mjs",
        r#"
import { createElement, forwardRef } from 'react';

const joinClasses = (...parts) => parts.filter((part) => part).join(' ');
const mergeProps = (base, extra) => ({ ...base, ...extra });
const copyEntries = (entries) => entries.reduce((out, [key, value]) => {
  out[key] = value;
  return out;
}, {});
const renderNode = ([tag, attrs]) => createElement(tag, attrs);
const nodes = [
  ['circle', { cx: 12, cy: 12, r: 8 }],
  ['path', { d: 'M8 12h8' }],
];

const toCamelCase = (string) => {
  let out = '';
  let upperNext = false;
  for (const ch of string) {
    if (ch === '-' || ch === '_' || ch <= ' ') {
      upperNext = out.length > 0;
      continue;
    }
    out += upperNext ? ch.toUpperCase() : ch;
    upperNext = false;
  }
  return out;
};
const toPascalCase = (string) => {
  const camelCase = toCamelCase(string);
  return camelCase.charAt(0).toUpperCase() + camelCase.slice(1);
};
const makeIcon = (iconData) => {
  const Component = forwardRef(({ className = '', size = 24, color = 'currentColor', ...rest }, ref) => {
    const defaults = copyEntries([
      ['className', joinClasses('package-icon', className)],
      ['width', size],
      ['height', size],
      ['viewBox', '0 0 24 24'],
      ['fill', 'none'],
      ['stroke', color],
    ]);
    const props = mergeProps({
      ref,
      ...defaults,
      ...('extra' in rest && { 'data-extra': rest.extra }),
    }, rest);
    return createElement('svg', props, [...nodes.map(renderNode), ...[]]);
  });
  if (iconData.name) {
    Component.displayName = toPascalCase(iconData.name);
  }
  return Component;
};
const BaseIcon = makeIcon({ name: 'badge-icon', size: 24, node: nodes });

export default function BadgeIcon(props) {
  return createElement(BaseIcon, mergeProps({ 'data-icon': 'badge' }, props));
}
"#,
    );
    write(
        dir.path(),
        "src/App.tsx",
        r#"
import { BadgeIcon } from 'synthetic-ui';
export default function App() {
  return <main><BadgeIcon aria-label="Badge" size={32} color="red" className="caller-class" /></main>;
}
"#,
    );

    let model = extract(dir.path(), Path::new("src/App.tsx")).expect("extract");
    sm::validate(&model).expect("valid source model");
    let component = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App component")
        .id
        .clone();
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component,
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand");
    let Node::Element(main) = &expanded.model.components[0].root else {
        panic!("main element: {:#?}", expanded.model.components[0].root)
    };
    let [Node::Element(svg)] = main.children.as_slice() else {
        panic!("one expanded svg child: {main:#?}")
    };
    assert_eq!(svg.tag, "svg");
    assert!(
        matches!(svg.props.get("width"), Some(sm::Expr::Literal { value }) if value.as_f64() == Some(32.0)),
        "width: {:?}",
        svg.props
    );
    assert!(
        matches!(svg.props.get("stroke"), Some(sm::Expr::Literal { value }) if value.as_str() == Some("red")),
        "stroke: {:?}",
        svg.props
    );
    assert!(
        matches!(svg.props.get("data-icon"), Some(sm::Expr::Literal { value }) if value.as_str() == Some("badge")),
        "data-icon: {:?}",
        svg.props
    );
    let evidence = svg.class_evidence.as_ref().expect("class evidence");
    assert!(
        evidence.closed,
        "class evidence must be closed: {evidence:#?}"
    );
    assert_eq!(class_names(evidence), vec!["caller-class", "package-icon"]);

    let tags = svg
        .children
        .iter()
        .map(|node| match node {
            Node::Element(element) => element.tag.as_str(),
            other => panic!("non-element package child: {other:#?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(tags, vec!["circle", "path"]);
    for child in &svg.children {
        let Node::Element(element) = child else {
            unreachable!()
        };
        assert!(
            element
                .class_evidence
                .as_ref()
                .is_none_or(|evidence| evidence.closed),
            "child class evidence must be closed when present: {element:#?}"
        );
    }
}
