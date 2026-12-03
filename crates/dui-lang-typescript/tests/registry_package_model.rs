//! Installed registry package data enters the model without executing package code.
use dui_core::source_model::{Expr, Node};
use dui_lang_typescript::extract;
use std::{fs, path::Path};

fn write_lucide(root: &Path) {
    let package = root.join("node_modules/lucide-react/dist/esm/icons");
    fs::create_dir_all(&package).expect("icon directory");
    fs::write(
        root.join("node_modules/lucide-react/package.json"),
        r#"{"name":"lucide-react","version":"1.77.0"}"#,
    )
    .expect("manifest");
    fs::write(
        root.join("node_modules/lucide-react/dist/esm/lucide-react.mjs"),
        "export { default as Search, default as SearchIcon } from './icons/search.mjs';\n",
    )
    .expect("export index");
    fs::write(
        package.join("search.mjs"),
        r#"
const __iconData = {
  name: "search",
  size: 24,
  node: [["path", { d: "m21 21-4.3-4.3", key: "a" }], ["circle", { cx: 11, cy: 11, r: 8, key: "b" }]]
};
export default __iconData;
"#,
    )
    .expect("icon data");
}

#[test]
fn lucide_icon_exports_become_intrinsic_svg_with_literal_geometry() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    write_lucide(dir.path());
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import { Search } from 'lucide-react';
export default function App() { return <main><Search aria-hidden size={32} color="red" strokeWidth={1.75} /></main> }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("app");
    let Node::Element(main) = &app.root else {
        panic!("main")
    };
    let Node::Element(svg) = &main.children[0] else {
        panic!("svg: {:?}", main.children)
    };
    assert_eq!(svg.tag, "svg");
    assert_eq!(svg.module, None);
    assert_eq!(svg.package.as_deref(), Some("lucide-react@1.77.0"));
    assert!(
        matches!(svg.props.get("width"), Some(Expr::Literal { value }) if value.as_f64() == Some(32.0))
    );
    assert!(
        matches!(svg.props.get("stroke"), Some(Expr::Literal { value }) if value.as_str() == Some("red"))
    );
    assert!(
        matches!(svg.props.get("viewBox"), Some(Expr::Literal { value }) if value.as_str() == Some("0 0 24 24"))
    );
    assert!(
        matches!(svg.props.get("stroke-width"), Some(Expr::Literal { value }) if value.as_f64() == Some(1.75)),
        "a lucide strokeWidth prop lowers to the SVG attribute: {:?}",
        svg.props
    );
    assert!(!svg.props.contains_key("strokeWidth"));
    let Node::Element(path) = &svg.children[0] else {
        panic!("path")
    };
    assert_eq!(path.tag, "path");
    assert!(
        matches!(path.props.get("d"), Some(Expr::Literal { value }) if value.as_str() == Some("m21 21-4.3-4.3"))
    );
    assert!(
        svg.children
            .iter()
            .any(|node| matches!(node, Node::Element(element) if element.tag == "circle"))
    );
}

#[test]
fn xyflow_components_are_explicit_runtime_layout_placeholders() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let package = dir.path().join("node_modules/@xyflow/react");
    fs::create_dir_all(&package).expect("package directory");
    fs::write(
        package.join("package.json"),
        r#"{"name":"@xyflow/react","version":"13.0.2"}"#,
    )
    .expect("manifest");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import { ReactFlow, Background } from '@xyflow/react';
export default function App() { return <main><ReactFlow><Background /></ReactFlow></main> }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("app");
    let Node::Element(main) = &app.root else {
        panic!("main")
    };
    let Node::Fragment(fragment) = &main.children[0] else {
        panic!("fragment: {:?}", main.children)
    };
    let Node::Placeholder(placeholder) = &fragment.children[0] else {
        panic!("placeholder: {:?}", fragment.children)
    };
    assert!(placeholder.reason.contains("@xyflow/react"));
    assert!(placeholder.reason.contains("runtime"));
    assert!(
        fragment
            .children
            .iter()
            .skip(1)
            .any(|node| matches!(node, Node::Placeholder(_)))
    );
}

#[test]
fn missing_or_unknown_lucide_exports_stay_external_elements() {
    for installed in [false, true] {
        let dir = tempfile::tempdir().expect("temporary fixture");
        if installed {
            write_lucide(dir.path());
        }
        fs::write(
            dir.path().join("App.tsx"),
            r#"
import { Search, UnknownIcon } from 'lucide-react';
export default function App() { return <main><Search /><UnknownIcon /></main> }
"#,
        )
        .expect("entry");
        let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
        let app = model
            .components
            .iter()
            .find(|component| component.name == "App")
            .expect("app");
        let Node::Element(main) = &app.root else {
            panic!("main")
        };
        let unknown_index = if installed { 1 } else { 0 };
        if installed {
            assert!(matches!(&main.children[0], Node::Element(element) if element.tag == "svg"));
        }
        let Node::Element(external) = &main.children[unknown_index] else {
            panic!("external: {:?}", main.children)
        };
        assert_eq!(external.module.as_deref(), Some("lucide-react"));
        assert_eq!(external.package, None);
    }
}
