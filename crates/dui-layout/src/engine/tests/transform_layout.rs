//! Transforms, motion paths, 3D scenes and grid gaps against Chrome 151. Positions are
//! `getBoundingClientRect()` relative to the container; paint order was read from pixels.

use super::*;
use sm::StyleProperty as P;

type Style = Vec<(P, sm::StyleValue)>;
type Rect4 = (f64, f64, f64, f64);

fn tagged(id: &str, tag: &str, style: Style, children: Vec<sm::Node>) -> sm::Node {
    let mut node = element(id, tag, children);
    node.style = style
        .into_iter()
        .map(|(property, value)| declaration(property, value))
        .collect();
    sm::Node::Element(node)
}

fn div(id: &str, style: Style, children: Vec<sm::Node>) -> sm::Node {
    tagged(id, "div", style, children)
}

fn sized(width: f64, height: f64, style: Style) -> Style {
    let mut out = vec![(P::Width, px(width)), (P::Height, px(height))];
    out.extend(style);
    out
}

fn length_px(value: f64) -> sm::Length {
    sm::Length {
        value,
        unit: sm::LengthUnit::Px,
    }
}

fn percent(value: f64) -> sm::StyleValue {
    length(value, sm::LengthUnit::Percent)
}

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn transform(operation: sm::TransformOperation) -> (P, sm::StyleValue) {
    (
        P::Transform,
        sm::StyleValue::Transforms {
            operations: vec![operation],
        },
    )
}

fn moved(x: f64, y: f64, z: Option<f64>) -> (P, sm::StyleValue) {
    transform(sm::TransformOperation::Translate(sm::TranslateOperation {
        translate: sm::TranslateAxes {
            x: length_px(x),
            y: length_px(y),
            z: z.map(length_px),
        },
    }))
}

fn quarter_turn() -> (P, sm::StyleValue) {
    transform(sm::TransformOperation::Rotate(sm::RotateOperation {
        rotate: sm::RotateDegrees { degrees: 90.0 },
    }))
}

fn turned_y(degrees: f64) -> (P, sm::StyleValue) {
    transform(sm::TransformOperation::Rotate3d(sm::Rotate3dOperation {
        rotate3d: sm::RotateAxisDegrees {
            x: 0.0,
            y: 1.0,
            z: 0.0,
            degrees,
        },
    }))
}

fn shared() -> (P, sm::StyleValue) {
    (P::TransformDepthMode, keyword("shared"))
}

/// A box over the whole of its containing block.
fn cover(style: Style) -> Style {
    let mut out = sized(
        100.0,
        100.0,
        vec![
            (P::Position, keyword("absolute")),
            (P::Left, px(0.0)),
            (P::Top, px(0.0)),
        ],
    );
    out.extend(style);
    out
}

/// The painted bounds of a box through the nearest matrix around it.
fn painted(tree: &BoxTree, id: &str) -> Rect4 {
    fn find<'n>(
        node: &'n BoxNode,
        id: &str,
        page: crate::transform::Homography,
    ) -> Option<(&'n BoxNode, crate::transform::Homography)> {
        let page = node.transform.as_ref().map_or(page, |own| own.page);
        if node.id == id {
            return Some((node, page));
        }
        node.children.iter().find_map(|child| find(child, id, page))
    }
    let flat = crate::transform::plane(&crate::transform::IDENTITY);
    let (node, page) = find(&tree.root, id, flat).unwrap_or_else(|| panic!("missing box {id}"));
    crate::transform::painted_bounds(node, &page).expect("bounds")
}

fn assert_near(actual: Rect4, expected: Rect4, name: &str) {
    let pairs = [
        (actual.0, expected.0),
        (actual.1, expected.1),
        (actual.2, expected.2),
        (actual.3, expected.3),
    ];
    // Chrome gives thousandths of a pixel.
    assert!(
        pairs.iter().all(|(a, b)| (a - b).abs() < 0.002),
        "{name}: {actual:?} instead of {expected:?}"
    );
}

fn depth_order(tree: &BoxTree, id: &str) -> Vec<String> {
    let root = box_by_id(tree, id);
    assert!(
        !root
            .unresolved
            .iter()
            .any(|reason| reason.starts_with("transformDepthMode")),
        "{:?}",
        root.unresolved
    );
    root.transform.as_ref().expect("scene").depth_order.clone()
}

#[test]
fn blockified_inline_elements_take_transforms() {
    let span = |tag: &str, extra: Style| {
        let mut style = sized(100.0, 20.0, vec![moved(50.0, 7.0, None)]);
        style.extend(extra);
        tagged("span", tag, style, vec![])
    };
    let absolute = |position: &str| {
        vec![
            (P::Position, keyword(position)),
            (P::Left, px(0.0)),
            (P::Top, px(0.0)),
        ]
    };
    let in_display = |display: &str| vec![(P::Display, keyword(display))];
    for (name, holder, child) in [
        ("absolute", vec![], span("span", absolute("absolute"))),
        ("fixed", vec![], span("span", absolute("fixed"))),
        (
            "float",
            vec![],
            span("span", vec![(P::Float, keyword("left"))]),
        ),
        ("flex item", in_display("flex"), span("span", vec![])),
        ("grid item", in_display("grid"), span("span", vec![])),
        (
            "generated flex item",
            in_display("flex"),
            span(sm::GENERATED_BEFORE_TAG, vec![]),
        ),
    ] {
        let tree = laid_out(div("root", holder, vec![child]));
        assert_near(painted(&tree, "span"), (50.0, 7.0, 100.0, 20.0), name);
    }
}

#[test]
fn an_inline_replaced_element_turns_in_its_line() {
    let picture = |tag: &str, extra: Style| {
        let mut style = sized(40.0, 20.0, vec![quarter_turn()]);
        style.extend(extra);
        laid_out(div(
            "root",
            vec![],
            vec![text("x", "x"), tagged("picture", tag, style, vec![])],
        ))
    };
    let relative = |tree: &BoxTree| {
        let node = box_by_id(tree, "picture");
        let (x, y, w, h) = painted(tree, "picture");
        (x - node.x, y - node.y, w, h)
    };
    for (tag, extra) in [
        ("img", vec![]),
        ("input", vec![(P::BoxSizing, keyword("border-box"))]),
    ] {
        let tree = picture(tag, extra);
        assert!(box_by_id(&tree, "picture").x > 0.0, "{tag} is in the line");
        assert_near(relative(&tree), (10.0, -10.0, 20.0, 40.0), tag);
    }
    // The content box is off the centre of the border box, which only the borders tell.
    let mut borders: Style = [P::BorderTopWidth, P::BorderRightWidth, P::BorderBottomWidth]
        .map(|side| (side, px(10.0)))
        .to_vec();
    borders.push((P::BorderLeftWidth, px(30.0)));
    borders.push((P::BorderStyle, keyword("solid")));
    borders.push((P::TransformReferenceBox, keyword("contentBox")));
    let tree = picture("img", borders);
    assert_near(relative(&tree), (30.0, -30.0, 40.0, 80.0), "content box");
}

#[test]
fn grouping_properties_flatten_a_shared_context() {
    let turned_back = |extra: Style, unmodeled: Option<(&str, &str)>| {
        let mut style = sized(100.0, 100.0, vec![shared(), turned_y(60.0)]);
        style.extend(extra);
        let mut middle = div(
            "middle",
            style,
            vec![div(
                "inner",
                sized(100.0, 100.0, vec![turned_y(-60.0)]),
                vec![],
            )],
        );
        if let (Some((property, value)), sm::Node::Element(element)) = (unmodeled, &mut middle) {
            element.unmodeled_style.push(sm::UnmodeledStyle {
                substituted_value: None,
                css_property: property.to_owned(),
                syntax: sm::StyleSyntax::Stylesheet,
                text: format!("{property}: {value}"),
                affects_paint: false,
                affects_layout: false,
                location: location(),
            });
        }
        let tree = laid_out(div(
            "viewer",
            sized(100.0, 100.0, vec![(P::PerspectiveDistance, px(200.0))]),
            vec![middle],
        ));
        painted(&tree, "inner")
    };
    let whole = (0.0, 0.0, 100.0, 100.0);
    let flat = (35.983, -6.07, 25.296, 112.14);
    let mask = sm::StyleValue::FillLayers {
        layers: vec![sm::FillLayer {
            paint: sm::FillPaint::Solid {
                color: "#000000".to_owned(),
            },
            size: None,
            position: None,
            repeat: None,
            clip: None,
            origin: None,
            mode: None,
            composite: None,
            blend_mode: None,
            resolution: None,
            filter: Vec::new(),
        }],
    };
    let filter = |operations| sm::StyleValue::Filters { operations };
    let clip = sm::StyleValue::ClipShape {
        clips: vec![sm::ClipShapeClip {
            shape: motion_line(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]),
            reference_box: None,
        }],
    };
    for (name, style, expected) in [
        ("nothing", vec![], whole),
        ("opacity 1", vec![(P::Opacity, number(1.0))], whole),
        ("no filter", vec![(P::Filter, filter(vec![]))], whole),
        ("contain", vec![(P::Containment, keyword("paint"))], whole),
        ("opacity", vec![(P::Opacity, number(0.5))], flat),
        ("clip", vec![(P::OverflowX, keyword("clip"))], flat),
        (
            "filter",
            vec![(
                P::Filter,
                filter(vec![sm::FilterOperation::Brightness { amount: 1.0 }]),
            )],
            flat,
        ),
        ("backdrop", vec![(P::BackdropBlur, px(1.0))], flat),
        ("clip-path", vec![(P::ClipShape, clip)], flat),
        ("mask", vec![(P::MaskLayers, mask)], flat),
        ("blend", vec![(P::BlendMode, keyword("multiply"))], flat),
        ("isolate", vec![(P::Isolation, keyword("isolate"))], flat),
    ] {
        assert_near(turned_back(style, None), expected, name);
    }
    for (property, value, expected) in [
        ("will-change", "opacity", flat),
        ("will-change", "transform, filter", flat),
        ("will-change", "transform", whole),
        ("view-transition-name", "a", flat),
        ("view-transition-name", "none", whole),
        ("-webkit-box-reflect", "below", flat),
    ] {
        let actual = turned_back(vec![], Some((property, value)));
        assert_near(actual, expected, &format!("{property}: {value}"));
    }
}

#[test]
fn an_atomic_inline_scene_keeps_its_depth_order() {
    let planes = || {
        vec![
            div("red", cover(vec![moved(0.0, 0.0, Some(10.0))]), vec![]),
            div("blue", cover(vec![moved(0.0, 0.0, Some(-10.0))]), vec![]),
        ]
    };
    let scene = |children| {
        div(
            "scene",
            sized(
                100.0,
                100.0,
                vec![(P::Display, keyword("inline-block")), shared()],
            ),
            children,
        )
    };
    let tree = laid_out(div("root", vec![], vec![scene(planes())]));
    assert_eq!(depth_order(&tree, "scene"), ["blue", "scene", "red"]);
    // The transform is on a static box, which still holds the absolute planes.
    assert!(box_by_id(&tree, "red").unresolved.is_empty());
    // A scene that shares the depth around it has its planes in the outer scene.
    let mut inner = planes();
    inner.truncate(1);
    let tree = laid_out(div(
        "outer",
        sized(
            100.0,
            100.0,
            vec![shared(), (P::Position, keyword("relative"))],
        ),
        vec![
            scene(inner),
            div("between", cover(vec![moved(0.0, 0.0, Some(5.0))]), vec![]),
        ],
    ));
    assert_eq!(
        depth_order(&tree, "outer"),
        ["outer", "scene", "between", "red"]
    );
    assert!(depth_order(&tree, "scene").is_empty());
}

#[test]
fn an_atomic_inline_box_hides_its_back_face_in_an_outer_scene() {
    let tree = |hidden: bool| {
        let mut face = sized(100.0, 100.0, vec![(P::Display, keyword("inline-block"))]);
        if hidden {
            face.push((P::BackFaceVisibility, keyword("hidden")));
        }
        laid_out(div(
            "scene",
            sized(200.0, 200.0, vec![shared(), turned_y(180.0)]),
            vec![text("x", "x"), div("face", face, vec![])],
        ))
    };
    let hidden = |tree: &BoxTree| {
        box_by_id(tree, "face")
            .transform
            .as_ref()
            .is_some_and(|own| own.back_face_hidden)
    };
    assert!(hidden(&tree(true)));
    assert!(!hidden(&tree(false)));
}

#[test]
fn depth_ties_follow_the_paint_order_of_z_index() {
    let scene = |children| {
        laid_out(div(
            "scene",
            sized(
                100.0,
                100.0,
                vec![shared(), (P::Position, keyword("relative"))],
            ),
            children,
        ))
    };
    let plane = |id: &str, z: Option<f64>, index: Option<f64>| {
        let mut style = Style::new();
        style.extend(z.map(|z| moved(0.0, 0.0, Some(z))));
        style.extend(index.map(|index| (P::ZIndex, number(index))));
        div(id, cover(style), vec![])
    };
    // Tree order is back to front already, but `zIndex` alone would put red on top.
    let tree = scene(vec![
        plane("red", Some(0.0), Some(5.0)),
        plane("blue", Some(10.0), Some(1.0)),
    ]);
    assert_eq!(depth_order(&tree, "scene"), ["scene", "red", "blue"]);
    // Red and blue lie in one plane.
    let tree = scene(vec![
        plane("red", None, Some(2.0)),
        plane("blue", None, Some(1.0)),
        plane("lime", Some(-10.0), None),
    ]);
    assert_eq!(
        depth_order(&tree, "scene"),
        ["lime", "scene", "blue", "red"]
    );
    // `zIndex` and depth agree, so the usual paint order stays.
    let tree = scene(vec![
        plane("red", Some(10.0), Some(2.0)),
        plane("blue", Some(0.0), Some(1.0)),
    ]);
    assert!(depth_order(&tree, "scene").is_empty());
}

#[test]
fn planes_that_paint_nothing_do_not_disturb_the_order() {
    let scene = |third: sm::Node| {
        laid_out(div(
            "scene",
            sized(
                100.0,
                100.0,
                vec![shared(), (P::Position, keyword("relative"))],
            ),
            vec![
                div("red", cover(vec![moved(0.0, 0.0, Some(10.0))]), vec![]),
                div("blue", cover(vec![moved(0.0, 0.0, Some(-10.0))]), vec![]),
                third,
            ],
        ))
    };
    let flat = transform(sm::TransformOperation::Scale(sm::ScaleOperation {
        scale: sm::ScaleAxes {
            x: 0.0,
            y: 0.0,
            z: None,
        },
    }));
    for (name, style) in [
        ("edge-on", vec![turned_y(90.0)]),
        ("scaled to nothing", vec![flat]),
        (
            "hidden back face",
            vec![turned_y(140.0), (P::BackFaceVisibility, keyword("hidden"))],
        ),
    ] {
        let tree = scene(div("third", cover(style), vec![]));
        let order = depth_order(&tree, "scene");
        // The plane is listed, so that it is not painted with its parent.
        assert!(order.contains(&"third".to_owned()), "{name}: {order:?}");
        let seen: Vec<_> = order.iter().filter(|id| *id != "third").collect();
        assert_eq!(seen, ["blue", "scene", "red"], "{name}");
    }
    // A plane inside an edge-on one can face the viewer and needs a pass of its own.
    let tree = laid_out(div(
        "scene",
        sized(100.0, 100.0, vec![shared()]),
        vec![div(
            "edge",
            sized(100.0, 100.0, vec![shared(), turned_y(90.0)]),
            vec![div(
                "facing",
                sized(100.0, 100.0, vec![turned_y(-90.0)]),
                vec![],
            )],
        )],
    ));
    assert_eq!(depth_order(&tree, "scene"), ["scene", "edge", "facing"]);
    assert_near(painted(&tree, "facing"), (0.0, 0.0, 100.0, 100.0), "facing");
}

#[test]
fn static_boxes_with_depth_or_a_path_hold_absolute_boxes() {
    let badge = |tag: &str| {
        tagged(
            "badge",
            tag,
            sized(
                10.0,
                10.0,
                vec![
                    (P::Position, keyword("absolute")),
                    (P::Left, px(5.0)),
                    (P::Top, px(5.0)),
                ],
            ),
            vec![],
        )
    };
    let path = (
        P::OffsetPath,
        sm::StyleValue::ClipShape {
            clips: vec![sm::ClipShapeClip {
                shape: motion_line(&[(0.0, 0.0), (1.0, 0.0)]),
                reference_box: None,
            }],
        },
    );
    for (name, holder, x) in [
        ("depth", vec![shared()], 45.0),
        ("path", vec![path], 45.0),
        ("nothing", vec![], 5.0),
    ] {
        let mut style = vec![
            (P::MarginStart, px(40.0)),
            (P::PaddingTop, px(30.0)),
            (P::Height, px(50.0)),
        ];
        style.extend(holder);
        let tree = laid_out(div(
            "root",
            sized(300.0, 150.0, vec![(P::Position, keyword("relative"))]),
            vec![div("holder", style, vec![badge("div")])],
        ));
        let node = box_by_id(&tree, "badge");
        assert_eq!((node.x, node.y), (x, 5.0), "{name}");
    }
    // A flex item is a block whatever its tag says; an inline box holds nothing.
    let item = sized(50.0, 50.0, vec![(P::MarginStart, px(40.0)), shared()]);
    for (display, x) in [("flex", 45.0), ("block", 5.0)] {
        let tree = laid_out(div(
            "root",
            sized(
                300.0,
                150.0,
                vec![
                    (P::Position, keyword("relative")),
                    (P::Display, keyword(display)),
                ],
            ),
            vec![tagged("holder", "span", item.clone(), vec![badge("b")])],
        ));
        assert_eq!(box_by_id(&tree, "badge").x, x, "{display}");
    }
}

fn shape_clip(
    shape: sm::ClipShape,
    reference_box: Option<sm::ClipShapeReferenceBox>,
) -> (P, sm::StyleValue) {
    (
        P::OffsetPath,
        sm::StyleValue::ClipShape {
            clips: vec![sm::ClipShapeClip {
                shape,
                reference_box,
            }],
        },
    )
}

fn at(x: sm::Length, y: sm::Length) -> sm::ClipShapeCenter {
    let axis = |offset| sm::ClipShapeCenterAxis {
        alignment: 0.0,
        offset: Some(sm::LengthSum::Length(offset)),
    };
    sm::ClipShapeCenter {
        x: axis(x),
        y: axis(y),
    }
}

fn ray(contain: bool, center: Option<sm::ClipShapeCenter>) -> sm::ClipShape {
    sm::ClipShape::Ray(sm::ClipShapeRay {
        ray: sm::ClipShapeRayShape {
            angle: 90.0,
            size: None,
            contain,
            center,
        },
    })
}

fn circle(radius: f64, center: Option<sm::ClipShapeCenter>) -> sm::ClipShape {
    sm::ClipShape::Circle(sm::ClipShapeCircle {
        circle: sm::ClipShapeCircleShape {
            radius: Some(sm::ClipShapeRadius::Length(length_px(radius).into())),
            center,
        },
    })
}

/// A 200×120 content box with borders of 10px and paddings of 30px, but for the left ones.
fn framed(border_left: f64, padding_left: f64, children: Vec<sm::Node>) -> BoxTree {
    laid_out(div(
        "root",
        sized(
            200.0,
            120.0,
            vec![
                (P::Position, keyword("relative")),
                (P::BoxSizing, keyword("content-box")),
                (P::BorderStyle, keyword("solid")),
                (P::BorderTopWidth, px(10.0)),
                (P::BorderRightWidth, px(10.0)),
                (P::BorderBottomWidth, px(10.0)),
                (P::BorderLeftWidth, px(border_left)),
                (P::PaddingTop, px(30.0)),
                (P::PaddingEnd, px(30.0)),
                (P::PaddingBottom, px(30.0)),
                (P::PaddingStart, px(padding_left)),
            ],
        ),
        children,
    ))
}

fn mover(path: (P, sm::StyleValue), extra: Style) -> sm::Node {
    let mut style = sized(
        20.0,
        10.0,
        vec![path, (P::OffsetRotateMode, keyword("fixed"))],
    );
    style.extend(extra);
    div("mover", style, vec![])
}

#[test]
fn a_path_starts_at_the_place_of_the_box() {
    use sm::ClipShapeReferenceBox as B;
    let line = |reference| shape_clip(motion_line(&[(0.0, 0.0), (100.0, 0.0)]), reference);
    let placed = |position: &str, left: f64, top: f64| {
        vec![
            (P::Position, keyword(position)),
            (P::Left, px(left)),
            (P::Top, px(top)),
        ]
    };
    let offset_position = vec![
        (P::OffsetPositionX, px(10.0)),
        (P::OffsetPositionY, px(20.0)),
    ];
    for (name, sibling, reference, extra, (x, y)) in [
        ("first child", false, None, vec![], (30.0, 35.0)),
        ("after a sibling", true, None, vec![], (30.0, 85.0)),
        (
            "coordinate box",
            true,
            Some(B::ContentBox),
            vec![],
            (30.0, 85.0),
        ),
        ("offset position", true, None, offset_position, (30.0, 85.0)),
        (
            "absolute",
            false,
            None,
            placed("absolute", 60.0, 70.0),
            (60.0, 75.0),
        ),
        (
            "relative",
            false,
            None,
            placed("relative", 15.0, 5.0),
            (45.0, 40.0),
        ),
    ] {
        let mut children = Vec::new();
        if sibling {
            children.push(div("sibling", vec![(P::Height, px(50.0))], vec![]));
        }
        children.push(mover(line(reference), extra));
        let tree = framed(10.0, 30.0, children);
        let node = box_by_id(&tree, "mover");
        assert!(node.unresolved.is_empty(), "{name}: {:?}", node.unresolved);
        assert_near(painted(&tree, "mover"), (x, y, 20.0, 10.0), name);
    }
}

#[test]
fn positions_of_a_path_count_in_its_coordinate_box() {
    use sm::ClipShapeReferenceBox as B;
    let distance = |value| vec![(P::OffsetDistance, percent(value))];
    let position = || {
        vec![
            (P::OffsetPositionX, px(30.0)),
            (P::OffsetPositionY, px(40.0)),
        ]
    };
    let automatic = vec![
        (P::OffsetPositionX, keyword("auto")),
        (P::OffsetPositionY, keyword("auto")),
    ];
    let given = || Some(at(length_px(30.0), length_px(40.0)));
    for (name, path, extra, (x, y)) in [
        (
            "ray",
            shape_clip(ray(false, None), None),
            distance(100.0),
            (222.5, 95.0),
        ),
        (
            "ray in the padding box",
            shape_clip(ray(false, None), Some(B::PaddingBox)),
            distance(100.0),
            (217.5, 95.0),
        ),
        (
            "ray in the content box",
            shape_clip(ray(false, None), Some(B::ContentBox)),
            distance(100.0),
            (175.0, 95.0),
        ),
        (
            "ray at a position",
            shape_clip(ray(false, given()), None),
            distance(100.0),
            (50.0, 35.0),
        ),
        (
            "circle",
            shape_clip(circle(20.0, None), None),
            position(),
            (40.0, 35.0),
        ),
        (
            "circle in the content box",
            shape_clip(circle(20.0, None), Some(B::ContentBox)),
            position(),
            (65.0, 75.0),
        ),
        (
            "contained ray past its end",
            shape_clip(ray(true, None), None),
            distance(150.0),
            (257.5, 95.0),
        ),
        (
            "contained ray before its start",
            shape_clip(ray(true, None), None),
            distance(-50.0),
            (77.5, 95.0),
        ),
        (
            "ray from the box",
            shape_clip(ray(false, None), None),
            automatic,
            (15.0, 35.0),
        ),
    ] {
        let tree = framed(20.0, 5.0, vec![mover(path, extra)]);
        let node = box_by_id(&tree, "mover");
        assert!(node.unresolved.is_empty(), "{name}: {:?}", node.unresolved);
        assert_near(painted(&tree, "mover"), (x, y, 20.0, 10.0), name);
    }
}

#[test]
fn an_atomic_inline_box_follows_a_path_in_the_box_of_its_line() {
    let half = || sm::Length {
        value: 50.0,
        unit: sm::LengthUnit::Percent,
    };
    let around = || shape_clip(circle(50.0, Some(at(half(), half()))), None);
    let polygon = shape_clip(
        sm::ClipShape::Polygon(sm::ClipShapePolygon {
            polygon: sm::ClipShapePolygonShape {
                points: [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]
                    .map(|(x, y)| sm::ClipShapePoint {
                        x: sm::Length {
                            value: x,
                            unit: sm::LengthUnit::Percent,
                        }
                        .into(),
                        y: sm::Length {
                            value: y,
                            unit: sm::LengthUnit::Percent,
                        }
                        .into(),
                    })
                    .to_vec(),
                fill_rule: None,
                round: None,
            },
        }),
        None,
    );
    let inline = |tag: &str, path: (P, sm::StyleValue), extra: Style, after: Vec<sm::Node>| {
        let mut style = sized(
            20.0,
            20.0,
            vec![
                (P::Display, keyword("inline-block")),
                (P::OffsetRotateMode, keyword("fixed")),
                path,
            ],
        );
        style.extend(extra);
        let mut children = vec![text("x", "x"), tagged("mover", tag, style, vec![])];
        children.extend(after);
        laid_out(div("root", sized(200.0, 100.0, vec![]), children))
    };
    let along = |value| vec![(P::OffsetDistance, value)];
    for (name, tag, path, extra, (x, y)) in [
        ("circle", "div", around(), vec![], (140.0, 40.0)),
        (
            "ray",
            "div",
            shape_clip(ray(false, None), None),
            along(percent(100.0)),
            (140.0, 40.0),
        ),
        ("polygon", "div", polygon, along(px(200.0)), (190.0, -10.0)),
        ("image", "img", around(), vec![], (140.0, 40.0)),
    ] {
        let tree = inline(tag, path, extra, vec![]);
        let node = box_by_id(&tree, "mover");
        assert!(node.unresolved.is_empty(), "{name}: {:?}", node.unresolved);
        assert_near(painted(&tree, "mover"), (x, y, 20.0, 20.0), name);
    }
    // Beside a block the line is in an anonymous box, which is then the containing block.
    let tree = inline(
        "div",
        around(),
        vec![],
        vec![div("after", vec![(P::Height, px(10.0))], vec![])],
    );
    let line = tree
        .root
        .children
        .iter()
        .find(|child| child.kind == "anonymous-block")
        .expect("line box");
    assert_near(
        painted(&tree, "mover"),
        (140.0, line.y + line.height / 2.0 - 10.0, 20.0, 20.0),
        "anonymous",
    );
    // A box outside the inline box cannot be found from inside it. That is said.
    let absolute = div(
        "inner",
        sized(
            10.0,
            10.0,
            vec![around(), (P::Position, keyword("absolute"))],
        ),
        vec![],
    );
    let tree = laid_out(div(
        "root",
        sized(200.0, 100.0, vec![]),
        vec![
            text("x", "x"),
            div(
                "atomic",
                sized(50.0, 50.0, vec![(P::Display, keyword("inline-block"))]),
                vec![absolute],
            ),
        ],
    ));
    let inner = box_by_id(&tree, "inner");
    assert!(inner.transform.is_none());
    assert!(
        inner
            .unresolved
            .iter()
            .any(|reason| reason.starts_with("offsetPath: the containing block")),
        "{:?}",
        inner.unresolved
    );
}

fn grid(columns: &[f64], count: usize, extra: Style) -> sm::Node {
    let cells = (0..count)
        .map(|index| {
            div(
                &format!("cell-{index}"),
                vec![(P::Height, px(20.0))],
                vec![],
            )
        })
        .collect();
    let mut style = vec![
        (P::Display, keyword("grid")),
        (P::Width, px(200.0)),
        (P::GridTemplateColumns, fixed_grid_tracks(columns)),
        (P::ColumnGap, px(10.0)),
        (P::RowGap, px(10.0)),
    ];
    style.extend(extra);
    div("grid", style, cells)
}

fn gaps(tree: &BoxTree) -> Vec<Rect4> {
    box_by_id(tree, "grid")
        .gaps
        .iter()
        .map(|gap| (gap.x, gap.y, gap.width, gap.height))
        .collect()
}

#[test]
fn gaps_of_a_right_to_left_grid_lie_between_its_tracks() {
    let rtl = vec![(P::WritingDirection, keyword("rtl"))];
    let tree = laid_out(div("root", vec![], vec![grid(&[40.0, 40.0, 40.0], 4, rtl)]));
    assert_eq!(
        gaps(&tree),
        [
            (100.0, 0.0, 10.0, 50.0),
            (150.0, 0.0, 10.0, 50.0),
            (60.0, 20.0, 140.0, 10.0),
        ]
    );
}

#[test]
fn gaps_move_with_their_grid() {
    // The gutter of the other edge moves the contents by 15px.
    let root = element(
        "root",
        "div",
        vec![grid(
            &[40.0, 40.0],
            2,
            vec![
                (P::OverflowX, keyword("hidden")),
                (P::OverflowY, keyword("scroll")),
                (P::ScrollbarGutter, keyword("stable both-edges")),
            ],
        )],
    );
    let tree = scrollbar_test_tree(root, sm::ScrollbarType::Classic, Some(15.0), Some(11.0));
    assert_eq!(box_by_id(&tree, "cell-0").x, 15.0);
    assert_eq!(gaps(&tree), [(55.0, 0.0, 10.0, 20.0)]);
    // The second block goes to the second column, with the grid inside it.
    let tree = laid_out(div(
        "root",
        vec![
            (P::Width, px(420.0)),
            (P::Height, px(40.0)),
            (P::ColumnCount, number(2.0)),
            (P::ColumnGap, px(20.0)),
            (P::ColumnFill, keyword("auto")),
        ],
        vec![
            div(
                "first",
                vec![(P::Height, px(40.0)), (P::BreakInside, keyword("avoid"))],
                vec![],
            ),
            div(
                "second",
                vec![(P::BreakInside, keyword("avoid"))],
                vec![grid(&[40.0, 40.0], 2, vec![])],
            ),
        ],
    ));
    assert_eq!(gaps(&tree), [(260.0, 0.0, 10.0, 20.0)]);
}

#[test]
fn image_orientation_decides_which_side_is_the_width() {
    // The stored pixels are 40×20 with Exif orientation 6, so the natural size is 20×40.
    let picture = |display: &str, orientation: Option<&str>, width: Option<f64>| {
        let mut style = vec![(P::Display, keyword(display))];
        style.extend(orientation.map(|value| (P::ImageOrientation, keyword(value))));
        style.extend(width.map(|width| (P::Width, px(width))));
        let mut image = tagged("image", "img", style, vec![]);
        if let sm::Node::Element(element) = &mut image {
            for (name, value) in [
                ("intrinsicWidth", 20),
                ("intrinsicHeight", 40),
                ("intrinsicOrientation", 6),
            ] {
                element.props.insert(
                    name.to_owned(),
                    sm::Expr::Literal {
                        value: serde_json::json!(value),
                    },
                );
            }
        }
        let tree = laid_out(div("root", vec![], vec![text("x", "x"), image]));
        let node = box_by_id(&tree, "image");
        (node.width, node.height)
    };
    for display in ["inline", "block"] {
        assert_eq!(picture(display, None, None), (20.0, 40.0), "{display}");
        assert_eq!(picture(display, None, Some(100.0)), (100.0, 200.0));
        let none = Some("none");
        assert_eq!(picture(display, none, None), (40.0, 20.0), "{display}");
        assert_eq!(picture(display, none, Some(100.0)), (100.0, 50.0));
        // Chrome dropped the angles. A quarter turn of the stored pixels stands them up.
        let turned = Some("rotate-90");
        assert_eq!(picture(display, turned, None), (20.0, 40.0), "{display}");
    }
}

#[test]
fn the_fallback_of_a_value_bar_takes_no_part_in_layout() {
    for tag in ["progress", "meter"] {
        let size = |children| {
            let bar = tagged(
                "bar",
                tag,
                vec![(P::Display, keyword("inline-block"))],
                children,
            );
            let tree = laid_out(div("root", vec![], vec![text("x", "x"), bar]));
            let node = box_by_id(&tree, "bar");
            assert!(
                node.children.is_empty() && node.text_lines.is_empty(),
                "{tag}"
            );
            (node.width, node.height)
        };
        let fallback = vec![text("fallback", "a long text no browser shows")];
        assert_eq!(size(fallback), size(vec![]), "{tag}");
    }
}

#[test]
fn generated_boxes_take_and_inherit_transforms() {
    use sm::StyleProperty as P;
    let ops = |operations| sm::StyleValue::Transforms { operations };
    let quarter = ops(vec![sm::TransformOperation::Rotate(sm::RotateOperation {
        rotate: sm::RotateDegrees { degrees: 90.0 },
    })]);
    let generated = |tag: &str, extra: Vec<sm::StyleDeclaration>| {
        let mut node = element(&format!("host::{tag}"), tag, vec![]);
        node.style = vec![
            declaration(P::Display, keyword("block")),
            declaration(P::Width, px(20.0)),
            declaration(P::Height, px(10.0)),
        ];
        node.style.extend(extra);
        sm::Node::Element(node)
    };
    let host = |own: Vec<sm::StyleDeclaration>, before: Vec<sm::StyleDeclaration>| {
        let mut host = element("host", "div", vec![]);
        host.style = vec![declaration(P::Width, px(100.0))];
        host.style.extend(own);
        host.generated_boxes = Some(Box::new(sm::GeneratedBoxes {
            before: Some(generated(sm::GENERATED_BEFORE_TAG, before)),
            after: Some(generated(sm::GENERATED_AFTER_TAG, vec![])),
            ..Default::default()
        }));
        layout_test_tree(host)
    };
    // A transform on `::before` is its own.
    let tree = host(vec![], vec![declaration(P::Transform, quarter.clone())]);
    let before = box_by_id(&tree, "host::dui:before");
    let transform = before.transform.as_ref().expect("before transform");
    let (x, y, w, h) = crate::transform::painted_bounds(before, &transform.page).expect("bounds");
    assert!(
        (w - 10.0).abs() < 1e-9 && (h - 20.0).abs() < 1e-9,
        "{x} {y} {w} {h}"
    );
    assert!(box_by_id(&tree, "host::dui:after").transform.is_none());
    // A transform on the host carries both generated boxes.
    let tree = host(vec![declaration(P::Transform, quarter)], vec![]);
    let host_box = box_by_id(&tree, "host");
    let page = host_box.transform.as_ref().expect("host transform").page;
    let after = box_by_id(&tree, "host::dui:after");
    assert!(after.transform.is_none());
    let (_, _, w, h) = crate::transform::painted_bounds(after, &page).expect("bounds");
    assert!((w - 10.0).abs() < 1e-9 && (h - 20.0).abs() < 1e-9);
}

#[test]
fn non_replaced_inline_boxes_take_no_transform() {
    use sm::StyleProperty as P;
    let turned = sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Rotate(sm::RotateOperation {
            rotate: sm::RotateDegrees { degrees: 30.0 },
        })],
    };
    let span = |display: &str| {
        let mut span = element("span", "span", vec![text("words", "Some words")]);
        span.style = vec![
            declaration(P::Display, keyword(display)),
            declaration(P::Transform, turned.clone()),
        ];
        let tree = laid_out(block(
            "root",
            vec![declaration(P::Width, px(300.0))],
            vec![sm::Node::Element(span)],
        ));
        tree_has_box(&tree, "span").then(|| box_by_id(&tree, "span").transform.is_some())
    };
    // CSS Transforms 1 §3: a non-replaced inline box is not transformable.
    assert_ne!(span("inline"), Some(true));
    assert_eq!(span("inline-block"), Some(true));
}

fn motion_bounds(
    path: sm::ClipShape,
    own: Vec<sm::StyleDeclaration>,
    size: (f64, f64),
) -> ((f64, f64, f64, f64), Vec<String>) {
    use sm::StyleProperty as P;
    let mut style = vec![
        declaration(P::Width, px(size.0)),
        declaration(P::Height, px(size.1)),
        declaration(
            P::OffsetPath,
            sm::StyleValue::ClipShape {
                clips: vec![sm::ClipShapeClip {
                    shape: path,
                    reference_box: None,
                }],
            },
        ),
    ];
    style.extend(own);
    let tree = laid_out(block(
        "root",
        vec![
            declaration(P::Width, px(200.0)),
            declaration(P::Height, px(200.0)),
        ],
        vec![block("mover", style, vec![])],
    ));
    let mover = box_by_id(&tree, "mover");
    let Some(transform) = mover.transform.as_ref() else {
        return (
            (f64::NAN, f64::NAN, f64::NAN, f64::NAN),
            mover.unresolved.clone(),
        );
    };
    (
        crate::transform::painted_bounds(mover, &transform.page).expect("bounds"),
        mover.unresolved.clone(),
    )
}

#[test]
fn a_ray_places_the_anchor_at_its_distance() {
    use sm::StyleProperty as P;
    let ray = sm::ClipShape::Ray(sm::ClipShapeRay {
        ray: sm::ClipShapeRayShape {
            angle: 90.0,
            size: None,
            contain: false,
            center: None,
        },
    });
    let percent = |value| sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Percent,
    };
    // Without an offset position the ray starts at the centre of the containing
    // block; closest-side is 100px, and a 90° bearing points right with no rotation.
    let (bounds, problems) = motion_bounds(
        ray.clone(),
        vec![declaration(P::OffsetDistance, percent(100.0))],
        (20.0, 20.0),
    );
    assert!(problems.is_empty(), "{problems:?}");
    assert!(near(bounds, (190.0, 90.0, 20.0, 20.0)), "{bounds:?}");
    // `contain` shortens the ray by half the larger side of the box, to 90px. It does not
    // limit the distance: 150% is 135px from the centre, as Chrome 151 places it.
    let contained = sm::ClipShape::Ray(sm::ClipShapeRay {
        ray: sm::ClipShapeRayShape {
            angle: 90.0,
            size: None,
            contain: true,
            center: None,
        },
    });
    let (bounds, _) = motion_bounds(
        contained,
        vec![declaration(P::OffsetDistance, percent(150.0))],
        (20.0, 20.0),
    );
    assert!(near(bounds, (225.0, 90.0, 20.0, 20.0)), "{bounds:?}");
}

#[test]
fn a_path_turns_the_box_with_its_direction() {
    use sm::StyleProperty as P;
    let path = motion_line(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]);
    // 150px along: the second segment, heading down, so the box turns 90°.
    let (bounds, problems) = motion_bounds(
        path.clone(),
        vec![declaration(P::OffsetDistance, px(150.0))],
        (20.0, 10.0),
    );
    assert!(problems.is_empty(), "{problems:?}");
    assert!(near(bounds, (95.0, 40.0, 10.0, 20.0)), "{bounds:?}");
    // An open path clamps the distance to its ends.
    let (bounds, _) = motion_bounds(
        path.clone(),
        vec![declaration(P::OffsetDistance, px(-40.0))],
        (20.0, 10.0),
    );
    assert!(near(bounds, (-10.0, -5.0, 20.0, 10.0)), "{bounds:?}");
    // A fixed angle replaces the path direction; `reverse` adds a half turn.
    let (bounds, _) = motion_bounds(
        path.clone(),
        vec![
            declaration(P::OffsetDistance, px(150.0)),
            declaration(P::OffsetRotateMode, keyword("fixed")),
        ],
        (20.0, 10.0),
    );
    assert!(near(bounds, (90.0, 45.0, 20.0, 10.0)), "{bounds:?}");
}

#[test]
fn a_circle_starts_at_its_rightmost_point() {
    use sm::StyleProperty as P;
    let circle = sm::ClipShape::Circle(sm::ClipShapeCircle {
        circle: sm::ClipShapeCircleShape {
            radius: Some(sm::ClipShapeRadius::Length(
                sm::Length {
                    value: 50.0,
                    unit: sm::LengthUnit::Px,
                }
                .into(),
            )),
            center: None,
        },
    });
    // The containing block is 200px square: the circle is centred at 100,100.
    let (bounds, problems) = motion_bounds(
        circle.clone(),
        vec![declaration(P::OffsetRotateMode, keyword("fixed"))],
        (20.0, 20.0),
    );
    assert!(problems.is_empty(), "{problems:?}");
    assert!(near(bounds, (140.0, 90.0, 20.0, 20.0)), "{bounds:?}");
    // A closed loop wraps: a full turn plus a quarter is the bottom point.
    let quarter = 2.0 * std::f64::consts::PI * 50.0;
    let (bounds, _) = motion_bounds(
        circle,
        vec![
            declaration(P::OffsetRotateMode, keyword("fixed")),
            declaration(P::OffsetDistance, px(quarter * 1.25)),
        ],
        (20.0, 20.0),
    );
    assert!(near(bounds, (90.0, 140.0, 20.0, 20.0)), "{bounds:?}");
}

#[test]
fn planes_of_a_3d_context_paint_back_to_front() {
    use sm::StyleProperty as P;
    let length = |value| sm::Length {
        value,
        unit: sm::LengthUnit::Px,
    };
    let moved = |y: f64, z: f64| sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Translate(sm::TranslateOperation {
            translate: sm::TranslateAxes {
                x: length(0.0),
                y: length(y),
                z: Some(length(z)),
            },
        })],
    };
    let square = |id: &str, transform: sm::StyleValue| {
        block(
            id,
            vec![
                declaration(P::Width, px(100.0)),
                declaration(P::Height, px(100.0)),
                declaration(P::Transform, transform),
            ],
            vec![],
        )
    };
    let scene_with = |more: Vec<sm::StyleDeclaration>, children| {
        let mut styles = vec![
            declaration(P::Width, px(100.0)),
            declaration(P::TransformDepthMode, keyword("shared")),
        ];
        styles.extend(more);
        laid_out(block("scene", styles, children))
    };
    let scene = |children| scene_with(Vec::new(), children);
    // The first child is in front of the scene and the second, moved over it, behind:
    // tree order would paint them the other way round.
    let tree = scene(vec![
        square("near", moved(0.0, 20.0)),
        square("far", moved(-100.0, -20.0)),
    ]);
    let root = box_by_id(&tree, "scene");
    assert_eq!(
        root.transform.as_ref().expect("scene").depth_order,
        vec!["far".to_owned(), "scene".to_owned(), "near".to_owned()],
        "{:?}",
        root.unresolved
    );
    assert!(
        box_by_id(&tree, "near")
            .transform
            .as_ref()
            .is_some_and(|t| t.shares_depth)
    );
    // A plane turned through the scene plane crosses it.
    let turned = sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Rotate3d(sm::Rotate3dOperation {
            rotate3d: sm::RotateAxisDegrees {
                x: 0.0,
                y: 1.0,
                z: 0.0,
                degrees: 40.0,
            },
        })],
    };
    // A scene that draws nothing has no surface that could cut it.
    let tree = scene(vec![square("turned", turned.clone())]);
    let empty = box_by_id(&tree, "scene");
    assert!((empty.transform.as_ref()).is_some_and(|scene| scene.depth_order.is_empty()));
    // Otherwise it is cut along the line where they meet and painted on either side of the
    // scene plane.
    let background = sm::StyleValue::Color {
        value: "#eeeeee".into(),
        css: None,
    };
    let background = vec![declaration(P::Background, background)];
    let tree = scene_with(background, vec![square("turned", turned)]);
    let root = box_by_id(&tree, "scene");
    let transform = root.transform.as_ref().expect("scene");
    assert_eq!(transform.depth_order, ["turned", "scene", "turned"]);
    assert_eq!(transform.depth_clips.len(), 3);
    assert!(transform.depth_clips[1].is_empty());
    assert!(transform.depth_clips[0].len() >= 3 && transform.depth_clips[2].len() >= 3);
    assert!(root.unresolved.is_empty(), "{:?}", root.unresolved);
}

#[test]
fn a_plane_inside_a_hidden_back_face_has_a_pass_of_its_own() {
    use sm::StyleProperty as P;
    let face = |id: &str, children: Vec<sm::Node>| {
        block(
            id,
            vec![
                declaration(P::Width, px(80.0)),
                declaration(P::Height, px(60.0)),
                declaration(P::TransformDepthMode, keyword("shared")),
                declaration(P::BackFaceVisibility, keyword("hidden")),
                declaration(
                    P::Transform,
                    sm::StyleValue::Transforms {
                        operations: vec![sm::TransformOperation::Rotate3d(sm::Rotate3dOperation {
                            rotate3d: sm::RotateAxisDegrees {
                                x: 0.0,
                                y: 1.0,
                                z: 0.0,
                                degrees: 180.0,
                            },
                        })],
                    },
                ),
            ],
            children,
        )
    };
    // The outer box shows its back and is hidden; the inner one is turned to the front.
    let tree = laid_out(face("outer", vec![face("inner", vec![])]));
    let transform = |id: &str| box_by_id(&tree, id).transform.clone().expect("transform");
    assert!(transform("outer").back_face_hidden);
    assert!(!transform("inner").back_face_hidden);
    // The hidden plane is listed too, so that no other pass paints it.
    assert_eq!(transform("outer").depth_order, ["outer", "inner"]);
}

#[test]
fn a_move_by_the_container_follows_its_content_box() {
    let by = |x, y| {
        transform(sm::TransformOperation::TranslateInContainer(
            sm::TranslateInContainerOperation {
                translate_in_container: sm::ContainerPercentages { x, y },
            },
        ))
    };
    let page = |width: f64, style: Style| {
        let card = div("card", sized(20.0, 10.0, style), vec![]);
        // Without the padding the content box is as wide as `width`.
        let padded = vec![(P::PaddingStart, px(30.0)), (P::PaddingTop, px(5.0))];
        laid_out(div("box", sized(width, 50.0, padded), vec![card]))
    };
    let place = |tree: &BoxTree| {
        let card = box_by_id(tree, "card");
        assert!(card.unresolved.is_empty(), "{:?}", card.unresolved);
        let page = card.transform.as_ref().expect("transform").page;
        crate::transform::map_point(&page, card.x, card.y).expect("point")
    };
    // The same model moves further in a wider container.
    assert_eq!(place(&page(100.0, vec![by(100.0, 0.0)])), (130.0, 5.0));
    assert_eq!(place(&page(300.0, vec![by(100.0, 0.0)])), (330.0, 5.0));
    assert_eq!(place(&page(300.0, vec![by(-50.0, 20.0)])), (-120.0, 15.0));
}

#[test]
fn the_offset_transform_composes_between_transform_and_rotate() {
    use sm::StyleProperty as P;
    let path = motion_line(&[(100.0, 100.0), (200.0, 100.0)]);
    let quarter = sm::TransformOperation::Rotate(sm::RotateOperation {
        rotate: sm::RotateDegrees { degrees: 90.0 },
    });
    let offset = sm::TransformOperation::Offset(sm::OffsetOperation {
        offset: sm::OffsetSlot::Path,
    });
    let fixed = declaration(P::OffsetRotateMode, keyword("fixed"));
    let with = |operations| {
        motion_bounds(
            path.clone(),
            vec![
                fixed.clone(),
                declaration(P::Transform, sm::StyleValue::Transforms { operations }),
            ],
            (40.0, 20.0),
        )
    };
    // `transform: rotate(90deg)` turns the box about its own centre, then the offset
    // places that centre on the path.
    let (bounds, problems) = with(vec![quarter.clone(), offset.clone()]);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(near(bounds, (90.0, 80.0, 20.0, 40.0)), "{bounds:?}");
    // `rotate: 90deg` comes after the offset and turns about the untransformed origin.
    let (bounds, _) = with(vec![offset, quarter.clone()]);
    assert!(near(bounds, (-80.0, 70.0, 20.0, 40.0)), "{bounds:?}");
    // Without its place in the list the order is unknown, which is reported.
    let (_, problems) = with(vec![quarter]);
    assert!(
        problems
            .iter()
            .any(|problem| problem.starts_with("offsetPath:")),
        "{problems:?}"
    );
}

#[test]
fn transforms_reach_the_box_matrix_and_never_move_layout() {
    use sm::StyleProperty as P;
    let ops = |operations| sm::StyleValue::Transforms { operations };
    let square = |id: &str, mut extra: Vec<sm::StyleDeclaration>, children| {
        extra.extend([
            declaration(P::Width, px(100.0)),
            declaration(P::Height, px(100.0)),
        ]);
        block(id, extra, children)
    };
    let moved = ops(vec![sm::TransformOperation::Translate(
        sm::TranslateOperation {
            translate: sm::TranslateAxes {
                x: sm::Length {
                    value: 60.0,
                    unit: sm::LengthUnit::Px,
                },
                y: sm::Length {
                    value: 20.0,
                    unit: sm::LengthUnit::Px,
                },
                z: None,
            },
        },
    )]);
    let turned = ops(vec![sm::TransformOperation::Rotate3d(
        sm::Rotate3dOperation {
            rotate3d: sm::RotateAxisDegrees {
                x: 0.0,
                y: 1.0,
                z: 0.0,
                degrees: 60.0,
            },
        },
    )]);
    let tree = laid_out(block(
        "root",
        vec![declaration(P::Width, px(400.0))],
        vec![
            square("moved", vec![declaration(P::Transform, moved)], vec![]),
            square(
                "viewer",
                vec![declaration(P::PerspectiveDistance, px(200.0))],
                vec![square(
                    "turned",
                    vec![declaration(P::Transform, turned)],
                    vec![],
                )],
            ),
        ],
    ));
    let moved = box_by_id(&tree, "moved");
    // A translation paints the box elsewhere; its layout box stays put.
    assert_eq!((moved.x, moved.y), (0.0, 0.0));
    let transform = moved.transform.as_ref().expect("matrix");
    let bounds = crate::transform::painted_bounds(moved, &transform.page).expect("bounds");
    assert_eq!(bounds, (60.0, 20.0, 100.0, 100.0));
    // rotateY(60deg) about the centre (50, 150) seen from 200px: the near left edge
    // grows to x 18.1, y 86.2..213.8; the far right edge shrinks to x 70.5.
    let turned = box_by_id(&tree, "turned");
    let transform = turned.transform.as_ref().expect("matrix");
    let (x, y, w, h) = crate::transform::painted_bounds(turned, &transform.page).expect("bounds");
    let near = |a: f64, b: f64| (a - b).abs() < 0.1;
    assert!(near(x, 18.1) && near(x + w, 70.5), "{x} {w}");
    assert!(near(y, 86.2) && near(y + h, 213.8), "{y} {h}");
}

#[test]
fn positioned_boxes_count_from_the_box_that_holds_them() {
    use sm::StyleProperty as P;
    // The static wrapper sits 30px inside the relative card. It must not move the badge.
    let badge = |position: &str, offset: Option<f64>| {
        let mut styles = vec![
            declaration(P::Position, keyword(position)),
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(10.0)),
        ];
        if let Some(offset) = offset {
            styles.push(declaration(P::Top, px(offset)));
            styles.push(declaration(P::Right, px(offset)));
        }
        let tree = laid_out(block(
            "root",
            vec![
                declaration(P::Width, px(300.0)),
                declaration(P::PaddingTop, px(20.0)),
                declaration(P::PaddingStart, px(20.0)),
            ],
            vec![block(
                "card",
                vec![
                    declaration(P::Position, keyword("relative")),
                    declaration(P::Width, px(200.0)),
                    declaration(P::PaddingTop, px(30.0)),
                    declaration(P::PaddingStart, px(30.0)),
                ],
                vec![block(
                    "wrapper",
                    vec![declaration(P::Height, px(40.0))],
                    vec![block("badge", styles, vec![])],
                )],
            )],
        ));
        let card = box_by_id(&tree, "card");
        let right = card.x + card.width;
        let badge = box_by_id(&tree, "badge");
        (badge.x, badge.y, right)
    };
    let (x, y, right) = badge("absolute", Some(4.0));
    assert_eq!((x, y), (right - 14.0, 24.0));
    // Without insets the box stays where it would have been in the flow.
    let (x, y, _) = badge("absolute", None);
    assert_eq!((x, y), (50.0, 50.0));
    let (_, y, _) = badge("fixed", Some(4.0));
    assert_eq!(y, 4.0);
}
