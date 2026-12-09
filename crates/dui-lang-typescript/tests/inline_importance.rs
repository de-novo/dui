use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::{fs, path::Path};

#[test]
fn static_host_style_objects_track_parsed_importance() {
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
    assert_eq!(importance(m::StyleProperty::Color), Some(Some(true)));
    assert_eq!(importance(m::StyleProperty::Width), Some(Some(false)));
    assert_eq!(importance(m::StyleProperty::Opacity), None);
    assert_eq!(root.unresolved_style.len(), 1, "{root:#?}");
}
