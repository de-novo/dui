//! `safeAreaInsets` on a 500×500 screen whose environment has a 47px top and a 34px bottom
//! inset. The root keeps its content in the safe area with padding, as a native screen does;
//! SwiftUI documents that a view ignoring the safe area "extends into" it on those edges.
use super::*;
use sm::StyleProperty as P;

fn bar(id: &str, height: f64, ignores: Option<&str>) -> sm::Node {
    let mut style = vec![declaration(P::Height, px(height))];
    if let Some(words) = ignores {
        style.push(declaration(P::SafeAreaInsets, keyword(words)));
    }
    let mut node = element(id, "div", Vec::new());
    node.style = style;
    sm::Node::Element(node)
}

fn screen(children: Vec<sm::Node>, insets: Option<sm::SafeAreaInsets>) -> BoxTree {
    let mut root = element("root", "div", children);
    root.style = vec![
        declaration(P::PaddingTop, px(47.0)),
        declaration(P::PaddingBottom, px(34.0)),
        declaration(P::Height, px(419.0)),
    ];
    let mut model = test_model(root);
    model.environment = Some(sm::ExpansionEnvironment {
        safe_area: insets,
        ..Default::default()
    });
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    layout_model(&model, &input, &mut measurer).expect("layout")
}

const NOTCH: sm::SafeAreaInsets = sm::SafeAreaInsets {
    top: 47.0,
    right: 0.0,
    bottom: 34.0,
    left: 0.0,
};

fn frame(tree: &BoxTree, id: &str) -> (f64, f64, f64, f64) {
    let node = box_by_id(tree, id);
    (node.x, node.y, node.width, node.height)
}

#[test]
fn a_box_that_ignores_the_safe_area_extends_to_the_screen_edge() {
    let children = |top: Option<&str>, middle: Option<&str>, bottom: Option<&str>| {
        vec![
            bar("bar", 40.0, top),
            bar("body", 339.0, middle),
            bar("tab", 40.0, bottom),
        ]
    };
    let tree = screen(
        children(Some("top"), Some("all"), Some("container")),
        Some(NOTCH),
    );
    // The bar grows up over the 47px inset; the tab bar down over the 34px one.
    assert_eq!(frame(&tree, "bar"), (0.0, 0.0, 500.0, 87.0));
    assert_eq!(frame(&tree, "tab"), (0.0, 426.0, 500.0, 74.0));
    // A box away from the boundary stays.
    assert_eq!(frame(&tree, "body"), (0.0, 87.0, 500.0, 339.0));
    // Only the named edges, and no keyboard is shown.
    let tree = screen(
        children(Some("bottom"), None, Some("keyboard")),
        Some(NOTCH),
    );
    assert_eq!(frame(&tree, "bar"), (0.0, 47.0, 500.0, 40.0));
    assert_eq!(frame(&tree, "tab"), (0.0, 426.0, 500.0, 40.0));
    // Without insets nothing moves.
    let tree = screen(children(Some("all"), None, Some("all")), None);
    assert_eq!(frame(&tree, "bar"), (0.0, 47.0, 500.0, 40.0));
}
