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
