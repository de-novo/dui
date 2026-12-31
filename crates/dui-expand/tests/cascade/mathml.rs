//! MathML elements: their namespace and what the user agent hides of them.

use crate::support::cases::expand;
use crate::support::model::{element_with_props, location, model_components, nested_target};
use dui_core::source_model as sm;
use dui_core::source_model::StyleProperty as P;
use serde_json::{Map, Value, json};

fn node(id: &str, tag: &str, attributes: &[(&str, &str)], children: Vec<Value>) -> Value {
    let props: Map<String, Value> = attributes
        .iter()
        .map(|(name, value)| ((*name).to_owned(), json!({"kind":"literal","value":value})))
        .collect();
    element_with_props(id, tag, Value::Object(props), children)
}

fn expanded(root: Value, css: &str) -> sm::SourceModel {
    let sheet =
        dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("parse stylesheet");
    let component = json!({"id":"root","name":"root","location":location(),"root":root});
    let mut source = model_components(vec![component], vec![], vec![]);
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    expand(&source, Some(800.0)).model
}

/// The value of a property as text, or `-` without a declaration.
fn shown(element: &sm::Element, property: P) -> String {
    let declaration = element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property);
    match declaration.map(|declaration| &declaration.value) {
        None => "-".into(),
        Some(sm::StyleValue::Keyword { value } | sm::StyleValue::Color { value, .. }) => {
            value.clone()
        }
        Some(sm::StyleValue::Number { value }) => value.to_string(),
        Some(sm::StyleValue::Length { value, unit }) => format!("{value}{unit:?}"),
        Some(other) => format!("{other:?}"),
    }
}

/// dui lays out no formulas: the parts stand in a line like the text around them.
#[test]
fn the_parts_of_a_formula_stand_in_a_line() {
    let top = node("top@0", "mi", &[("mathcolor", "#00ff00")], vec![]);
    let bottom = node("bottom@0", "mn", &[], vec![]);
    let fraction = node("fraction@0", "mfrac", &[], vec![top, bottom]);
    let block = node("math@0", "math", &[("display", "block")], vec![fraction]);
    let inline = node("math@1", "math", &[], vec![]);
    let root = node("root@0", "main", &[], vec![block, inline]);
    let model = expanded(root, "mi { color: #010203; }");
    let display = |path: &[usize]| shown(&nested_target(&model, path), P::Display);
    assert_eq!(display(&[0]), "block");
    assert_eq!(display(&[0, 0]), "inline");
    assert_eq!(display(&[0, 0, 0]), "inline");
    assert_eq!(display(&[1]), "inline");
    // An author rule without a namespace matches in every namespace.
    let top = nested_target(&model, &[0, 0, 0]);
    assert_eq!(shown(&top, P::Color), "#010203");
    for property in [P::MathDepth, P::MathStyle] {
        assert_eq!(shown(&top, property), "-", "{property:?}");
    }
    // The numerator is as large as the text around it, and its letters stay as they are.
    assert_eq!(shown(&top, P::FontSize), "16Px");
    assert_ne!(shown(&top, P::TextTransform), "math-auto");
    assert!(
        (model.files.iter()).any(|file| file.path == dui_css::ua::MATHML_USER_AGENT_PATH),
        "MathML user-agent declarations need their source file fact"
    );
}

/// KaTeX keeps the TeX source of each formula in an `annotation`.
#[test]
fn the_hidden_parts_of_a_formula_stay_hidden() {
    let row = node("row@0", "mrow", &[], vec![]);
    let source = node("source@0", "annotation", &[], vec![]);
    let semantics = node("semantics@0", "semantics", &[], vec![row, source]);
    let phantom = node("phantom@0", "mphantom", &[], vec![]);
    let math = node("math@0", "math", &[], vec![semantics, phantom]);
    let model = expanded(node("root@0", "main", &[], vec![math]), "");
    let part = |path: &[usize]| nested_target(&model, path);
    assert_eq!(shown(&part(&[0, 0, 0]), P::Display), "inline");
    assert_eq!(shown(&part(&[0, 0, 1]), P::Display), "none");
    assert_eq!(shown(&part(&[0, 1]), P::Visibility), "hidden");
}

/// HTML Standard §13.2.6: the token elements hold HTML again.
#[test]
fn html_inside_a_token_is_html() {
    let inside = node("inside@0", "div", &[], vec![]);
    let hidden = node("hidden@0", "span", &[("hidden", "")], vec![]);
    let text = node("text@0", "mtext", &[], vec![inside, hidden]);
    let unknown = node("unknown@0", "div", &[("hidden", "")], vec![]);
    let math = node("math@0", "math", &[], vec![text, unknown]);
    let model = expanded(node("root@0", "main", &[], vec![math]), "");
    let display = |path: &[usize]| shown(&nested_target(&model, path), P::Display);
    assert_eq!(display(&[0, 0, 0]), "block");
    assert_eq!(display(&[0, 0, 1]), "none");
    assert_eq!(display(&[0, 1]), "inline");
}
