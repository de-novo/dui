//! Pictures of icon sets, and sizes only native toolkits have.
use super::*;
use sm::StyleProperty as P;

type Style = Vec<(P, sm::StyleValue)>;

fn tagged(id: &str, tag: &str, style: Style, children: Vec<sm::Node>) -> sm::Element {
    let mut out = element(id, tag, children);
    out.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    out
}

fn boxes(root: sm::Element, measurer: &mut dyn TextMeasurer) -> BoxTree {
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 390.0,
        height: 844.0,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    layout_model(&test_model(root), &input, measurer).expect("layout")
}

fn icon(id: &str, style: Style, drawing: Option<(f64, f64)>) -> sm::Node {
    let mut out = tagged(id, "Icon", style, Vec::new());
    out.symbol = Some(Box::new(sm::Symbol {
        set: if drawing.is_some() {
            sm::SymbolSet::Custom
        } else {
            sm::SymbolSet::SfSymbols
        },
        name: "mic".to_owned(),
        glyph: None,
        drawing: drawing.map(|(width, height)| sm::SymbolDrawing {
            width,
            height,
            paths: Vec::new(),
        }),
    }));
    sm::Node::Element(out)
}

fn size(tree: &BoxTree, id: &str) -> (f64, f64) {
    let node = box_by_id(tree, id);
    (node.width, node.height)
}

/// Knows one symbol that is wider than tall, and wider still when it is bold.
struct Symbols(DeterministicTextMeasurer);
impl TextMeasurer for Symbols {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        self.0.measure(text, style, width)
    }

    fn symbol_extent(
        &mut self,
        _: &sm::Symbol,
        weight: f64,
        variant: &str,
        _: &str,
    ) -> Option<(f64, f64)> {
        let circled = if variant == "circle" { 1.5 } else { 1.0 };
        Some((circled * weight / 400.0, 0.75))
    }
}

#[test]
fn a_symbol_is_a_square_of_the_font_size_or_has_the_shape_of_its_drawing() {
    let root = tagged(
        "root",
        "div",
        vec![(P::Display, keyword("flex")), (P::FontSize, px(20.0))],
        vec![
            icon("plain", vec![(P::FontSize, px(24.0))], Some((48.0, 48.0))),
            icon("inherits", Vec::new(), Some((24.0, 24.0))),
            icon("wide", vec![(P::FontSize, px(10.0))], Some((96.0, 48.0))),
            icon(
                "sized",
                vec![(P::Width, px(40.0)), (P::Height, px(48.0))],
                Some((24.0, 24.0)),
            ),
        ],
    );
    let tree = boxes(root, &mut DeterministicTextMeasurer::default());
    assert_eq!(size(&tree, "plain"), (24.0, 24.0));
    assert_eq!(size(&tree, "inherits"), (20.0, 20.0));
    assert_eq!(size(&tree, "wide"), (20.0, 10.0));
    assert_eq!(size(&tree, "sized"), (40.0, 48.0));
}

#[test]
fn a_symbol_of_the_operating_system_takes_the_size_it_measures() {
    let tree = |measurer: &mut dyn TextMeasurer| {
        let bold = tagged(
            "bold",
            "div",
            vec![
                (P::Display, keyword("flex")),
                (P::FontWeight, sm::StyleValue::Number { value: 600.0 }),
                (P::SymbolVariant, keyword("circle")),
            ],
            vec![icon("inner", vec![(P::FontSize, px(20.0))], None)],
        );
        boxes(
            tagged(
                "root",
                "div",
                vec![(P::Display, keyword("flex")), (P::FontSize, px(20.0))],
                vec![icon("outer", Vec::new(), None), sm::Node::Element(bold)],
            ),
            measurer,
        )
    };
    let measured = tree(&mut Symbols(DeterministicTextMeasurer::default()));
    assert_eq!(size(&measured, "outer"), (20.0, 15.0));
    assert_eq!(size(&measured, "inner"), (45.0, 15.0));
    let unknown = tree(&mut DeterministicTextMeasurer::default());
    assert_eq!(size(&unknown, "inner"), (20.0, 20.0));
}

/// Flutter 3.41 `FittedBox` around a 200×50 child, in a box of 100×100: `applyBoxFit` gives
/// the scales. The boxes keep their own layout; the transform draws them scaled.
#[test]
fn a_fitted_box_scales_its_content_into_its_own_size() {
    let shown = |fit: &str, size: Style| {
        let child = tagged(
            "child",
            "div",
            vec![(P::Width, px(200.0)), (P::Height, px(50.0))],
            Vec::new(),
        );
        let mut style = vec![(P::SubtreeFit, keyword(fit))];
        style.extend(size);
        let fitted = tagged("fitted", "FittedBox", style, vec![sm::Node::Element(child)]);
        let root = tagged(
            "root",
            "div",
            vec![(P::Width, px(100.0))],
            vec![sm::Node::Element(fitted)],
        );
        let tree = boxes(root, &mut DeterministicTextMeasurer::default());
        let child = box_by_id(&tree, "child");
        let page = child
            .transform
            .as_ref()
            .map_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |transform| {
                crate::transform::affine(&transform.page).expect("affine")
            });
        let [a, b, c, d, e, f] = page;
        assert_eq!((b, c), (0.0, 0.0));
        let drawn = [
            a * child.x + e,
            d * child.y + f,
            a * child.width,
            d * child.height,
        ];
        (
            size_of(&tree),
            drawn.map(|value| (value * 100.0).round() / 100.0),
        )
    };
    fn size_of(tree: &BoxTree) -> (f64, f64) {
        size(tree, "fitted")
    }
    let square = || vec![(P::Width, px(100.0)), (P::Height, px(100.0))];
    assert_eq!(shown("contain", square()).1, [0.0, 37.5, 100.0, 25.0]);
    assert_eq!(shown("scale-down", square()).1, [0.0, 37.5, 100.0, 25.0]);
    assert_eq!(shown("cover", square()).1, [-150.0, 0.0, 400.0, 100.0]);
    assert_eq!(shown("fill", square()).1, [0.0, 0.0, 100.0, 100.0]);
    assert_eq!(shown("fit-width", square()).1, [0.0, 37.5, 100.0, 25.0]);
    assert_eq!(shown("fit-height", square()).1, [-150.0, 0.0, 400.0, 100.0]);
    assert_eq!(shown("none", square()).1, [-50.0, 25.0, 200.0, 50.0]);
    // `Alignment.bottomLeft`, then `Alignment.topRight` where the content is larger.
    let placed = |x: f64, y: f64| {
        let axis = |alignment| sm::FillAxisPosition {
            alignment,
            offset: None,
        };
        let position = sm::StyleValue::Position {
            x: axis(x),
            y: axis(y),
        };
        let mut style = square();
        style.push((P::ReplacedContentPosition, position));
        style
    };
    assert_eq!(
        shown("contain", placed(0.0, 1.0)).1,
        [0.0, 75.0, 100.0, 25.0]
    );
    assert_eq!(
        shown("cover", placed(1.0, 0.0)).1,
        [-300.0, 0.0, 400.0, 100.0]
    );
    // Flutter lays the child out without constraints, so a box without a size of its own
    // is reported, not fitted.
    let (_, drawn) = shown("contain", Vec::new());
    assert_eq!(drawn, [0.0, 0.0, 200.0, 50.0]);
}

/// SwiftUI `layoutPriority`: a stack of 100 points with three 60-point children that can
/// shrink to 10. The highest priority keeps its size and the lowest gives way first.
#[test]
fn space_goes_to_the_highest_priority_first() {
    let widths = |priorities: [f64; 3]| {
        let children = ["a", "b", "c"]
            .into_iter()
            .zip(priorities)
            .map(|(id, priority)| {
                sm::Node::Element(tagged(
                    id,
                    "div",
                    vec![
                        (P::Width, px(60.0)),
                        (P::MinWidth, px(10.0)),
                        (P::Height, px(10.0)),
                        (P::SpacePriority, sm::StyleValue::Number { value: priority }),
                    ],
                    Vec::new(),
                ))
            })
            .collect();
        let root = tagged(
            "root",
            "div",
            vec![(P::Display, keyword("flex")), (P::Width, px(100.0))],
            children,
        );
        let tree = boxes(root, &mut DeterministicTextMeasurer::default());
        ["a", "b", "c"].map(|id| size(&tree, id).0.round())
    };
    assert_eq!(widths([0.0, 0.0, 0.0]), [33.0, 33.0, 33.0]);
    assert_eq!(widths([0.0, 1.0, 0.0]), [20.0, 60.0, 20.0]);
    assert_eq!(widths([1.0, 2.0, 0.0]), [30.0, 60.0, 10.0]);
}
