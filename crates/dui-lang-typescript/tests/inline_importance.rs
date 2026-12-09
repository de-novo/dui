use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::{fs, path::Path};

#[test]
fn style_object_importance_is_left_to_the_ui_runtime() {
    let dir = tempfile::tempdir().expect("fixture");
    fs::write(
        dir.path().join("App.tsx"),
        r##"export default function App() {
  return <main style={{ color: "#ff0000 !important", width: "10px", opacity: Math.random() }} />;
}
"##,
    )
    .expect("write");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let m::Node::Element(root) = &model.components[0].root else {
        panic!("element root");
    };
    let importance = |property| {
        root.style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| declaration.important)
    };
    // A style object is script data, not CSS text: whether a runtime drops a value
    // ending in `!important` or applies it as important is not a CSS fact.
    assert_eq!(importance(m::StyleProperty::Color), Some(None));
    let color = root
        .style
        .iter()
        .find(|declaration| declaration.property == m::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(
            color,
            Some(m::StyleValue::Unresolved { reason, .. })
                if reason == dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON
        ),
        "{color:?}"
    );
    assert_eq!(importance(m::StyleProperty::Width), Some(Some(false)));
    assert_eq!(importance(m::StyleProperty::Opacity), None);
    assert_eq!(root.unresolved_style.len(), 1, "{root:#?}");
}
