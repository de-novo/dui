//! MathML elements: their namespace, the defaults of the user agent and the attributes that
//! stand for declarations.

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

/// `<math><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>` with changes.
fn formula(fraction: &[(&str, &str)]) -> Value {
    let script = node("exp@0", "mn", &[], vec![]);
    let base = node("base@0", "mi", &[("mathvariant", "normal")], vec![]);
    let power = node("power@0", "msup", &[], vec![base, script]);
    let top = node("top@0", "mi", &[], vec![]);
    let fraction = node("fraction@0", "mfrac", fraction, vec![top, power]);
    let math = node("math@0", "math", &[("display", "block")], vec![fraction]);
    node("root@0", "main", &[], vec![math])
}

#[test]
fn a_formula_has_the_defaults_of_the_mathml_sheet() {
    let model = expanded(formula(&[]), "mi { color: #010203; }");
    let math = nested_target(&model, &[0]);
    assert_eq!(shown(&math, P::Display), "block math");
    assert_eq!(shown(&math, P::MathStyle), "normal");
    assert_eq!(shown(&math, P::MathDepth), "0");
    assert_eq!(shown(&math, P::FontFamily), "math");
    let fraction = nested_target(&model, &[0, 0]);
    assert_eq!(shown(&fraction, P::FontSize), "math");
    assert_eq!(shown(&fraction, P::PaddingStart), "1Px");
    let top = nested_target(&model, &[0, 0, 0]);
    assert_eq!(shown(&top, P::MathDepth), "auto-add");
    assert_eq!(shown(&top, P::MathStyle), "compact");
    assert_eq!(shown(&top, P::TextTransform), "math-auto");
    // An author rule without a namespace matches in every namespace.
    assert_eq!(shown(&top, P::Color), "#010203");
    let base = nested_target(&model, &[0, 0, 1, 0]);
    assert_eq!(shown(&base, P::TextTransform), "none");
    // The depth its parent steps to is only known to layout, which passes it on.
    assert_eq!(shown(&base, P::MathDepth), "-");
    assert_eq!(shown(&base, P::MathShift), "compact");
    let script = nested_target(&model, &[0, 0, 1, 1]);
    assert_eq!(shown(&script, P::MathDepth), "add(1)");
    assert!(
        (model.files.iter()).any(|file| file.path == dui_css::ua::MATHML_USER_AGENT_PATH),
        "MathML user-agent declarations need their source file fact"
    );
}

#[test]
fn legacy_attributes_are_declarations() {
    let attributes = [
        ("displaystyle", "TRUE"),
        ("scriptlevel", "+2"),
        ("mathsize", "150%"),
        ("mathcolor", "#00ff00"),
        ("mathbackground", "no color"),
        ("dir", "RTL"),
        ("width", "50px"),
    ];
    let model = expanded(formula(&attributes), "");
    let fraction = nested_target(&model, &[0, 0]);
    for (property, value) in [
        (P::MathStyle, "normal"),
        (P::MathDepth, "add(2)"),
        (P::FontSize, "150Percent"),
        (P::Color, "#00ff00"),
        (P::Background, "-"),
        (P::WritingDirection, "rtl"),
        // Only spaces and padded rows take a width.
        (P::Width, "-"),
    ] {
        assert_eq!(shown(&fraction, property), value, "{property:?}");
    }
}

#[test]
fn spaces_add_their_height_and_depth() {
    let space = |attributes: &[(&str, &str)]| {
        let space = node("space@0", "mspace", attributes, vec![]);
        let math = node("math@0", "math", &[], vec![space]);
        let model = expanded(node("root@0", "main", &[], vec![math]), "");
        let space = nested_target(&model, &[0, 0]);
        [P::Width, P::Height].map(|property| shown(&space, property))
    };
    assert_eq!(
        space(&[("width", "2em"), ("height", "3px"), ("depth", "4px")]),
        ["2Em", "7Px"]
    );
    assert_eq!(space(&[("width", "50%"), ("depth", "4px")]), ["-", "4Px"]);
    assert_eq!(space(&[("width", "2")]), ["-", "-"]);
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
    assert_eq!(display(&[0]), "math");
    assert_eq!(display(&[0, 0]), "block math");
    assert_eq!(display(&[0, 0, 0]), "block");
    assert_eq!(display(&[0, 0, 1]), "none");
    assert_eq!(display(&[0, 1]), "block math");
}

#[test]
fn an_accent_is_as_large_as_its_base() {
    let base = node("base@0", "mi", &[], vec![]);
    let accent = node("accent@0", "mo", &[], vec![]);
    let over = node("over@0", "mover", &[("accent", "true")], vec![base, accent]);
    let math = node("math@0", "math", &[], vec![over]);
    let model = expanded(node("root@0", "main", &[], vec![math]), "");
    let base = nested_target(&model, &[0, 0, 0]);
    assert_eq!(shown(&base, P::MathShift), "compact");
    let accent = nested_target(&model, &[0, 0, 1]);
    assert_eq!(shown(&accent, P::MathDepth), "add(1)");
    // Layout reads the size its parent computed.
    assert_eq!(shown(&accent, P::FontSize), "inherit");
}
