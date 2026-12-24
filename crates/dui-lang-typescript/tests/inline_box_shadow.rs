//! Inline and built styles share the same box and text shadow grammars.
use dui_core::source_model::{self as m, Node, StyleProperty as P, StyleValue as V};
use dui_lang_typescript::{extract, extract_with_css};
use std::{fs, path::Path};

const LOCAL_GRAMMAR: &str =
    "box-shadow layer needs pixel lengths and an explicit color to resolve locally";

#[test]
fn text_shadow_uses_typed_layers_and_never_interprets_expression_identifiers_as_css() {
    let dir = tempfile::tempdir().expect("fixture");
    fs::create_dir_all(dir.path().join("dist")).expect("dist");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() {
          return <main>
            <span style={{ textShadow: "0 1px red, -2px 1em 3px currentColor" }} />
            <p className="shadow"/>
            <article style={{ textShadow: none }}/>
            <div style={{ textShadow: "0 1px red, 2px 2px -2px blue" }}/>
            <aside style={{ textShadow: "initial" }}/>
            <header style={{ textShadow: "unset" }}/>
            <footer style={{ textShadow: "revert-layer" }}/>
          </main>
        }"#,
    )
    .expect("tsx");
    fs::write(
        dir.path().join("dist/bundle.css"),
        ".shadow{text-shadow:0 1px red,-2px 1em 3px currentColor}",
    )
    .expect("css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/bundle.css")),
    )
    .expect("extract");
    m::validate(&model).expect("valid model");
    let Node::Element(root) = &model.components[0].root else {
        panic!("root {:?}", model.components[0].root)
    };
    let shadow = |tag| {
        &child(root, tag)
            .style
            .iter()
            .find(|decl| decl.property == P::TextShadow)
            .expect("mapped text shadow")
            .value
    };
    assert_eq!(shadow("span"), shadow("p"));
    assert!(
        matches!(shadow("span"), V::TextShadows { layers } if layers.len()==2 && layers[0].color.is_none())
    );
    for tag in ["article", "div", "footer"] {
        assert!(matches!(shadow(tag), V::Unresolved { .. }), "{tag}");
    }
    assert!(matches!(shadow("aside"),V::TextShadows { layers } if layers.is_empty()));
    assert!(matches!(shadow("header"),V::Keyword { value } if value=="inherit"));
}

#[test]
fn inline_box_shadow_uses_the_canonical_hex_list() {
    let dir = tempfile::tempdir().expect("fixture");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() {
  return (
    <main>
      <div style={{ boxShadow: "0 4px 12px rgba(15, 23, 42, 0.08)" }} />
      <div style={{ boxShadow: "0px 10px 15px -3px #0f172a1f,0px 4px 6px -4px #0f172a1a" }} />
      <div style={{ boxShadow: "0 18px 48px rgba(0, 0, 0, 0.45), 0 1px 2px rgb(1, 2, 3)" }} />
      <div style={{ boxShadow: "none" }} />
      <div style={{ boxShadow: "inset 0px 1px 2px 0px #0f172a14" }} />
      <div style={{ boxShadow: "1px 2px currentcolor" }} />
      <div style={{ boxShadow: "0 0.25rem 0.5rem #000" }} />
      <div style={{ boxShadow: "0 0 0 2px" }} />
    </main>
  );
}
"#,
    )
    .expect("write");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let Node::Element(root) = &model.components[0].root else {
        panic!("element root");
    };
    assert_eq!(
        shadow(root, "rgba(15, 23, 42, 0.08)"),
        &V::Keyword {
            value: "0px 4px 12px #0f172a14".into(),
        }
    );
    assert_eq!(
        shadow(root, "#0f172a1f,0px"),
        &V::Keyword {
            value: "0px 10px 15px -3px #0f172a1f, 0px 4px 6px -4px #0f172a1a".into(),
        }
    );
    let mixed = shadow(root, "rgba(0, 0, 0, 0.45)");
    let V::Keyword { value } = mixed else {
        panic!("mixed layers should resolve: {mixed:?}");
    };
    assert!(
        value.contains(", ") && !value.contains("rgb") && value.contains('#'),
        "{value}"
    );
    assert_eq!(
        mixed,
        &dui_css::cascade::typed_value(
            "box-shadow",
            "0 18px 48px rgba(0, 0, 0, 0.45), 0 1px 2px rgb(1, 2, 3)"
        )
    );
    assert_eq!(
        shadow(root, "none"),
        &V::Keyword {
            value: "none".into(),
        }
    );
    assert_eq!(
        shadow(root, "inset 0px 1px 2px 0px #0f172a14"),
        &V::Keyword {
            value: "inset 0px 1px 2px #0f172a14".into(),
        }
    );
    assert_unresolved(root, "currentcolor");
    assert_unresolved(root, "0.25rem");
    assert_unresolved(root, "0 0 0 2px");
}

#[test]
fn built_box_shadow_uses_the_same_canonical_list() {
    let dir = tempfile::tempdir().expect("fixture");
    fs::create_dir_all(dir.path().join("dist")).expect("dist");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() {
  return (
    <main>
      <section className="card" />
      <article className="soft" />
      <aside className="ink" />
      <header className="plain" />
    </main>
  );
}
"#,
    )
    .expect("tsx");
    fs::write(
        dir.path().join("dist/bundle.css"),
        ".card{box-shadow:0 4px 12px rgba(15, 23, 42, 0.08), inset 0 1px #112233}\
         .soft{box-shadow:0 0.25rem 0.5rem #000}\
         .ink{box-shadow:1px 2px currentcolor}\
         .plain{box-shadow:none}",
    )
    .expect("css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/bundle.css")),
    )
    .expect("extract");
    m::validate(&model).expect("valid model");
    let Node::Element(root) = &model.components[0].root else {
        panic!("element root");
    };
    let card = child(root, "section");
    assert_eq!(
        box_shadow(card),
        &dui_css::cascade::typed_value(
            "box-shadow",
            "0 4px 12px rgba(15, 23, 42, 0.08), inset 0 1px #112233"
        )
    );
    let V::Keyword { value } = box_shadow(card) else {
        panic!("card shadow should resolve: {:#?}", card.style);
    };
    assert!(
        value.contains(", ") && value.contains("inset ") && !value.contains("rgb"),
        "{value}"
    );
    assert!(
        card.style
            .iter()
            .filter(|declaration| declaration.property == P::ShadowX)
            .all(|declaration| matches!(declaration.value, V::Unresolved { .. })),
        "a multi-layer list must not collapse into shadowX: {:#?}",
        card.style
    );
    assert_eq!(
        box_shadow(child(root, "article")),
        &V::Keyword {
            value: "0px 0.25rem 0.5rem #000000".into(),
        }
    );
    assert_eq!(
        box_shadow(child(root, "aside")),
        &V::Keyword {
            value: "1px 2px currentcolor".into(),
        }
    );
    assert_eq!(
        box_shadow(child(root, "header")),
        &V::Keyword {
            value: "none".into(),
        }
    );
}

fn child<'a>(root: &'a m::Element, tag: &str) -> &'a m::Element {
    root.children
        .iter()
        .find_map(|node| match node {
            Node::Element(element) if element.tag == tag => Some(element),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing <{tag}>: {:#?}", root.children))
}

fn box_shadow(element: &m::Element) -> &V {
    let found: Vec<_> = element
        .style
        .iter()
        .filter(|declaration| declaration.property == P::BoxShadow)
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", element.style);
    &found[0].value
}

fn shadow<'a>(root: &'a m::Element, needle: &str) -> &'a V {
    let found: Vec<_> = declarations(root)
        .into_iter()
        .filter(|declaration| {
            declaration.property == P::BoxShadow && declaration.from.text.contains(needle)
        })
        .collect();
    assert_eq!(found.len(), 1, "{needle}: {found:#?}");
    assert!(
        !elements(root).iter().any(|element| {
            element
                .unresolved_style
                .iter()
                .any(|style| style.text.contains(needle))
        }),
        "{needle} was dropped as unsupported syntax"
    );
    &found[0].value
}

fn assert_unresolved(root: &m::Element, needle: &str) {
    let value = shadow(root, needle);
    assert!(
        matches!(value, V::Unresolved { reason, .. } if reason == LOCAL_GRAMMAR),
        "{needle}: {value:?}"
    );
}

fn declarations(root: &m::Element) -> Vec<&m::StyleDeclaration> {
    elements(root)
        .into_iter()
        .flat_map(|element| element.style.iter())
        .collect()
}

fn elements(root: &m::Element) -> Vec<&m::Element> {
    let mut out = Vec::new();
    fn walk<'a>(element: &'a m::Element, out: &mut Vec<&'a m::Element>) {
        out.push(element);
        for child in &element.children {
            if let Node::Element(child) = child {
                walk(child, out);
            }
        }
    }
    walk(root, &mut out);
    out
}
