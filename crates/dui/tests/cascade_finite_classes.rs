use dui_core::source_model::{self as sm, Node};
use dui_expand::{ExpandOptions, InputValues, expand_model};
use dui_lang_typescript::extract_with_css;
use std::fs;
use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect(path);
}

#[test]
fn guaranteed_classes_in_finite_dynamic_evidence_participate_in_the_cascade() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    write(
        dir.path(),
        "src/App.tsx",
        r#"
export default function Screen({flag}: any) {
  return <div className={flag ? "fixed" : "fixed tint"}>Copy</div>;
}
"#,
    );
    write(
        dir.path(),
        "built.css",
        ".fixed { position: fixed; }\n.tint { color: rgb(1, 2, 3); }\n",
    );
    let model = extract_with_css(
        dir.path(),
        Path::new("src/App.tsx"),
        Some(Path::new("built.css")),
    )
    .expect("extract");
    sm::validate(&model).expect("valid source model");
    let component = model
        .components
        .iter()
        .find(|component| component.name == "Screen")
        .expect("screen")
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
    let Node::Element(root) = &expanded.model.components[0].root else {
        panic!("element root")
    };
    let evidence = root.class_evidence.as_ref().expect("class evidence");
    assert!(evidence.closed);
    assert!(evidence.classes.iter().any(|class| {
        class.name == "fixed" && class.presence == sm::ElementClassPresence::Present
    }));
    assert!(evidence.classes.iter().any(|class| {
        class.name == "tint" && class.presence == sm::ElementClassPresence::Maybe
    }));
    assert!(
        root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Position
                && matches!(
                    &declaration.value,
                    sm::StyleValue::Keyword { value } if value == "fixed"
                )
        }),
        "the guaranteed fixed class must decide position even while tint stays uncertain: {root:#?}"
    );
}
