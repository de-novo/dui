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

#[test]
fn grid_template_areas_shorthand_flows_end_to_end_from_css_to_layout() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    write(
        dir.path(),
        "src/App.tsx",
        r#"
export default function ScrollShell() {
  return (
    <div className="shell">
      <div className="viewport" />
      <div className="track-y" />
      <div className="track-x" />
    </div>
  );
}
"#,
    );
    write(
        dir.path(),
        "built.css",
        r#"
.shell {
  display: grid;
  width: 100%;
  height: 100%;
  grid-template: ". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto;
}
.track-y {
  grid-area: scrollbar-y;
  width: 14px;
}
.track-x {
  grid-area: scrollbar-x;
  height: 12px;
}
"#,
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
        .find(|component| component.name == "ScrollShell")
        .expect("ScrollShell")
        .id
        .clone();
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: component.clone(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand");
    sm::validate(&expanded.model).expect("valid expanded model");

    for (viewport_w, viewport_h) in [(1440.0, 920.0), (390.0, 844.0)] {
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        let tree = dui_layout::layout_model(
            &expanded.model,
            &dui_layout::LayoutInput {
                component: component.clone(),
                width: viewport_w,
                height: viewport_h,
                root_font_size: Some(16.0),
                font_scale: None,
                zoom: None,
                color_scheme: None,
            },
            &mut measurer,
        )
        .expect("layout");
        assert!(tree.root.unresolved.is_empty(), "{:#?}", tree.root);
        let [viewport_box, track_y, track_x] = tree.root.children.as_slice() else {
            panic!("expected 3 children, got {:?}", tree.root.children);
        };
        assert!((viewport_box.x - 0.0).abs() < 0.01, "{viewport_box:?}");
        assert!(
            (viewport_box.width - (viewport_w - 14.0)).abs() < 0.01,
            "{viewport_box:?}"
        );
        assert!(
            (track_y.x - (viewport_w - 14.0)).abs() < 0.01,
            "{track_y:?}"
        );
        assert!((track_y.width - 14.0).abs() < 0.01, "{track_y:?}");
        assert!(
            (track_y.height - (viewport_h - 12.0)).abs() < 0.01,
            "{track_y:?}"
        );
        assert!(
            (track_x.y - (viewport_h - 12.0)).abs() < 0.01,
            "{track_x:?}"
        );
        assert!((track_x.height - 12.0).abs() < 0.01, "{track_x:?}");
    }
}
