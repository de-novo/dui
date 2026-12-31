use super::{
    box_paint::{fill_ring, sample_bgra},
    *,
};
use crate::{raster::Pixel, shared::radii::EllipticalRadii};
use gpui::{Bounds, size};
use serde_json::{Value, json};

/// One box of a test scene: id, parent, x, y, width, height, border width and styles.
mod bounded;
mod colour_glyphs;
mod cover;
mod fields;
mod glass;
mod inline_boxes;
mod nested_masks;
mod operators;
mod pictures;
mod raised_shadow;
mod turned;

pub(in crate::shared) type Spec<'a> = (&'a str, Option<&'a str>, [f64; 5], Value);

/// Text-free glyphs: every fragment is a solid block, so tests need no window.
pub(super) struct Blocks;

impl Glyphs for Blocks {
    fn line(
        &mut self,
        fragment: &dui_layout::TextLineFragment,
        _: &str,
        (scale, _): (f32, f32),
    ) -> Option<(LineInk, f32)> {
        let width = (fragment.width as f32 * scale).round() as u32;
        let height = (fragment.height as f32 * scale).round() as u32;
        let ink = LineInk {
            mask: image::GrayImage::from_pixel(width, height, image::Luma([255])),
            left: 0,
            top: 0,
            pictures: Vec::new(),
        };
        Some((ink, 0.0))
    }

    fn field(&self, _: &SharedPainter<'_>, _: &BoxNode) -> Option<SetText> {
        None
    }

    fn canvas(&self, _: &SharedPainter<'_>, _: &BoxNode, _: Rect) -> Option<(Image, Rect)> {
        None
    }
}

/// Test keys in a spec's styles: `#text` makes a text run, `#tag` sets the tag, `#props` the props,
/// `#lines` lists text lines `[owner, x, y, width, height]` relative to the box,
/// `#inline` lists inline box fragments (with 1 for a cut left and right side), `#area` is the decoration area, and `#nobox` leaves the node out of layout.
fn test_key<'v>(styles: &'v Value, key: &str) -> Option<&'v Value> {
    styles.get(key)
}

fn model_node(specs: &[Spec<'_>], id: &str) -> Value {
    let (_, _, _, styles) = specs.iter().find(|spec| spec.0 == id).expect("spec");
    if test_key(styles, "#text").is_some() {
        return json!({"kind":"text","id":id,"text":"x"});
    }
    let style: Vec<Value> = styles
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(property, _)| !property.starts_with('#'))
        .map(|(property, value)| json!({"property": property, "value": value}))
        .collect();
    let children: Vec<Value> = specs
        .iter()
        .filter(|spec| spec.1 == Some(id))
        .map(|spec| model_node(specs, spec.0))
        .collect();
    let tag = test_key(styles, "#tag")
        .and_then(Value::as_str)
        .unwrap_or("div");
    let props = test_key(styles, "#props").cloned().unwrap_or(json!({}));
    let mut node =
        json!({"kind":"element","id":id,"tag":tag,"props":props,"style":style,"children":children});
    if let Some(symbol) = test_key(styles, "#symbol") {
        node["symbol"] = symbol.clone();
    }
    node
}

fn fragment(owner: Option<&str>, [x, y, width, height]: [f64; 4]) -> Value {
    let style = serde_json::to_value(dui_layout::TextStyle::default()).expect("style");
    json!({"line":0,"text":"x","nodeId":owner,"x":x,"y":y,"width":width,
        "height":height,"baseline":y,"style":style})
}

fn numbers(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect()
}

fn layout_node(specs: &[Spec<'_>], id: &str) -> Value {
    let (_, _, [x, y, width, height, border], styles) =
        specs.iter().find(|spec| spec.0 == id).expect("spec");
    let children: Vec<Value> = specs
        .iter()
        .filter(|spec| spec.1 == Some(id) && test_key(&spec.3, "#nobox").is_none())
        .map(|spec| layout_node(specs, spec.0))
        .collect();
    let text = test_key(styles, "#text").is_some();
    let mut lines: Vec<Value> = test_key(styles, "#lines")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|line| {
            let owner = line.get(0).and_then(Value::as_str);
            let rest = numbers(&json!(line.as_array().map(|line| line[1..].to_vec())));
            fragment(owner, [rest[0], rest[1], rest[2], rest[3]])
        })
        .collect();
    if text {
        lines.push(fragment(None, [0.0, 0.0, *width, *height]));
    }
    let inline: Vec<Value> = test_key(styles, "#inline")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|part| {
            let part = numbers(part);
            let cut = |side: usize| part.get(side) == Some(&1.0);
            json!({"line":0,"x":part[0],"y":part[1],"width":part[2],"height":part[3],
                "cutLeft":cut(4),"cutRight":cut(5)})
        })
        .collect();
    let area = test_key(styles, "#area").map(|area| {
        let area = numbers(area);
        json!({"x":area[0],"y":area[1],"width":area[2],"height":area[3]})
    });
    json!({"id":id,"kind":if text {"text"} else {"element"},"x":x,"y":y,
        "width":width,"height":height,
        "border":{"left":border,"top":border,"right":border,"bottom":border},
        "decorationArea":area,"textLines":lines,"inlineFragments":inline,"children":children})
}

/// Draws the scene's first box as a CPU group over `area` at `scale`, the way
/// `paint_group` does, without a window.
pub(in crate::shared) fn draw(specs: &[Spec<'_>], area: Rect, scale: f32) -> Raster {
    draw_on(specs, area, scale, None)
}

/// `draw`, or with `canvas` the page group: the first box is the page root, drawn
/// over the canvas colour.
fn draw_on(specs: &[Spec<'_>], area: Rect, scale: f32, canvas: Option<u32>) -> Raster {
    draw_scene(specs, area, scale, canvas, 1.0)
}

/// The scene's context and box tree.
pub(super) fn scene(specs: &[Spec<'_>]) -> (crate::shared::context::SharedPaintContext, BoxNode) {
    let root = specs[0].0;
    let model = json!({"components":[{"root": model_node(specs, root)}]});
    let env = crate::RenderEnv::default();
    let context = crate::shared::node_styles::shared_paint_context(&model, &env).expect("context");
    let node: BoxNode = serde_json::from_value(layout_node(specs, root)).expect("tree");
    (context, node)
}

/// `draw_on` with the boxes projected by `zoom`, as a viewer card at that zoom draws.
fn draw_scene(
    specs: &[Spec<'_>],
    area: Rect,
    scale: f32,
    canvas: Option<u32>,
    zoom: f32,
) -> Raster {
    let (context, mut node) = scene(specs);
    if zoom != 1.0 {
        crate::shared::projection::project(&mut node, point(px(0.0), px(0.0)), f64::from(zoom));
    }
    draw_tree((&context, &node), area, scale, canvas, zoom)
}

/// `draw_scene` of a context and a box tree.
fn draw_tree(
    (context, node): (&crate::shared::context::SharedPaintContext, &BoxNode),
    area: Rect,
    scale: f32,
    canvas: Option<u32>,
    zoom: f32,
) -> Raster {
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let mut painter = SharedPainter::new(context, &env, &coverage, zoom);
    if canvas.is_some() {
        painter = painter.with_canvas(&node.id, 0xffffffff);
    }
    let mut out = Raster::new(area, scale).expect("raster");
    if let Some(canvas) = canvas {
        out.pixels.fill(raster::color_pixel(canvas));
    }
    painter.find_glass(node);
    let drawer = Drawer {
        painter: &painter,
        shift: point(px(0.0), px(0.0)),
        page: canvas.map(|_| node.id.as_str()),
        cull: canvas.map(|_| area),
        resampled: false,
    };
    let steps = crate::paint_order::order(&painter, node);
    crate::shared::paint_tree::collect_raised(&steps, &mut painter.raised.borrow_mut());
    match (canvas, &steps[..]) {
        (None, [Step::Group(of, _, inner)]) => {
            assert_eq!(refusal(&painter, of, inner), None);
            drawer
                .group(&mut out, of, inner, None, &mut Blocks)
                .expect("drawn");
        }
        (None, steps) | (Some(_), steps) => {
            assert_eq!(check(&painter, steps, 0, None), None);
            drawer
                .steps(&mut out, steps, 1.0, &mut Blocks)
                .expect("drawn");
        }
    }
    out
}

/// Why the scene's first box cannot be drawn as a CPU group, if it cannot.
fn refused(specs: &[Spec<'_>]) -> Option<&'static str> {
    let (context, node) = scene(specs);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    crate::shared::paint_tree::collect_raised(&steps, &mut painter.raised.borrow_mut());
    match &steps[..] {
        [Step::Group(of, _, inner)] => refusal(&painter, of, inner),
        steps => check(&painter, steps, 0, None),
    }
}

/// A page of `cards` cards, each with opacity, a grid of children, a nested row and one
/// multiply child: the work of one frame with several CPU groups.
fn timing_page(cards: usize) -> Vec<(String, Option<String>, [f64; 5], Value)> {
    let mut specs = vec![(
        "page".to_owned(),
        None,
        [0.0, 0.0, 1000.0, 200.0 * cards as f64, 0.0],
        json!({}),
    )];
    for card in 0..cards {
        let id = format!("card{card}");
        let y = 200.0 * card as f64 + 10.0;
        specs.push((
            id.clone(),
            Some("page".to_owned()),
            [20.0, y, 600.0, 160.0, 1.0],
            json!({"opacity":{"kind":"number","value":0.9},
                "backgroundColor":{"kind":"color","value":"#ffffff"},
                "borderTopLeftRadius":{"kind":"length","value":8.0,"unit":"px"}}),
        ));
        for cell in 0..24 {
            let cell_id = format!("{id}-c{cell}");
            let (column, row) = ((cell % 8) as f64, (cell / 8) as f64);
            specs.push((
                cell_id.clone(),
                Some(id.clone()),
                [30.0 + column * 72.0, y + 10.0 + row * 48.0, 64.0, 40.0, 0.0],
                json!({"backgroundColor":{"kind":"color","value":"#3366cc"}}),
            ));
            specs.push((
                format!("{cell_id}-in"),
                Some(cell_id),
                [34.0 + column * 72.0, y + 14.0 + row * 48.0, 30.0, 12.0, 0.0],
                json!({"backgroundColor":{"kind":"color","value":"#ffcc00"}}),
            ));
        }
        specs.push((
            format!("{id}-blend"),
            Some(id.clone()),
            [400.0, y + 20.0, 120.0, 80.0, 0.0],
            json!({"backgroundColor":{"kind":"color","value":"#00ffff"},
                "blendMode":{"kind":"keyword","value":"multiply"}}),
        ));
    }
    specs
}

fn timing_specs(owned: &[(String, Option<String>, [f64; 5], Value)]) -> Vec<Spec<'_>> {
    owned
        .iter()
        .map(|(id, parent, geometry, style)| {
            (id.as_str(), parent.as_deref(), *geometry, style.clone())
        })
        .collect()
}

fn timing_report(label: &str, runs: u32, total: std::time::Duration) {
    eprintln!(
        "{label}: {:.1} us per frame ({runs} runs)",
        total.as_secs_f64() * 1e6 / f64::from(runs)
    );
}
/// CPU cost per frame of a page with several groups. Run with
/// `cargo +1.100.1 test --release --lib timing_of -- --ignored --nocapture`.
#[test]
#[ignore = "timing, run by hand"]
fn timing_of_a_page_with_several_groups() {
    for cards in [4, 12] {
        let owned = timing_page(cards);
        let specs = timing_specs(&owned);
        let (context, node) = scene(&specs);
        let env = crate::RenderEnv::default();
        let coverage = crate::shared::text_runs::GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        let runs = 200;
        // The paint order the GPU painter runs every frame anyway.
        let start = std::time::Instant::now();
        for _ in 0..runs {
            let steps = crate::paint_order::order(&painter, &node);
            std::hint::black_box(&steps);
        }
        timing_report(
            &format!("{cards} cards: paint order"),
            runs,
            start.elapsed(),
        );
        let steps = crate::paint_order::order(&painter, &node);
        crate::shared::paint_tree::collect_raised(&steps, &mut painter.raised.borrow_mut());
        let groups: Vec<_> = steps
            .iter()
            .filter_map(|step| {
                if let Step::Group(of, _, inner) = step {
                    Some((of, inner))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(groups.len(), cards);
        // The decision, check, extent and cache key of every group: the warm frame.
        let start = std::time::Instant::now();
        for _ in 0..runs {
            for (of, inner) in &groups {
                let node = of.node;
                assert!(effect(&painter, node).is_some());
                assert_eq!(refusal(&painter, of, inner), None);
                let empty = Values::new();
                let values = own(&painter, node).unwrap_or(&empty);
                let area = reach(&painter, node, values, extent(&painter, node, inner));
                let (_, offset) = raster::local(area, 2.0);
                let mut description = String::new();
                describe(&painter, node, offset, None, &mut description);
                std::hint::black_box(painter.group_key(&description, 2.0));
            }
        }
        timing_report(
            &format!("{cards} cards: warm groups"),
            runs,
            start.elapsed(),
        );
        // Drawing every group raster: the cold frame.
        let cold = 20;
        let start = std::time::Instant::now();
        for _ in 0..cold {
            for (of, inner) in &groups {
                let empty = Values::new();
                let values = own(&painter, of.node).unwrap_or(&empty);
                let area = reach(&painter, of.node, values, extent(&painter, of.node, inner));
                let (local, offset) = raster::local(area, 2.0);
                let mut out = Raster::new(local, 2.0).expect("raster");
                let drawer = Drawer {
                    painter: &painter,
                    shift: -offset,
                    page: None,
                    cull: None,
                    resampled: false,
                };
                drawer
                    .group(&mut out, of, inner, None, &mut Blocks)
                    .expect("drawn");
                std::hint::black_box(&out);
            }
        }
        timing_report(&format!("{cards} cards: cold draw"), cold, start.elapsed());
    }
}

fn area(width: f32, height: f32) -> Rect {
    Bounds {
        origin: point(px(0.0), px(0.0)),
        size: size(px(width), px(height)),
    }
}

fn at(raster: &Raster, x: i32, y: i32) -> Pixel {
    raster.pixels[(y * raster.width + x) as usize]
}

fn red() -> Value {
    json!({"backgroundColor":{"kind":"color","value":"#ff0000"}})
}

fn blue() -> Value {
    json!({"backgroundColor":{"kind":"color","value":"#0000ff"}})
}

#[test]
fn group_opacity_composites_the_children_first() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 90.0, 30.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 60.0, 30.0, 0.0], red()),
        ("b", Some("g"), [30.0, 0.0, 60.0, 30.0, 0.0], blue()),
    ];
    let out = draw(&specs, area(90.0, 30.0), 1.0);
    // The overlap is the blue child at half opacity; the red child does not show.
    assert_eq!(at(&out, 45, 15), [0.0, 0.0, 0.5, 0.5]);
    assert_eq!(at(&out, 10, 15), [0.5, 0.0, 0.0, 0.5]);
}

#[test]
fn opacity_applies_once_to_all_the_background_layers() {
    let flat = |color: &str| {
        json!({"paint": {"kind": "linearGradient", "angle": 90,
            "stops": [{"color": color}, {"color": color}]}})
    };
    let style = |compositing: &str| {
        json!({
            "opacity": {"kind": "number", "value": 0.5},
            "opacityCompositing": {"kind": "keyword", "value": compositing},
            "background": {"kind": "color", "value": "#00ff00"},
            "fillLayers": {"kind": "fillLayers", "layers": [flat("#ff0000"), flat("#0000ff")]},
        })
    };
    let bounds = [0.0, 0.0, 20.0, 20.0, 0.0];
    let out = draw(
        &[("g", None, bounds, style("group"))],
        area(20.0, 20.0),
        1.0,
    );
    // Only the front layer shows, faded.
    assert_eq!(at(&out, 10, 10), [0.0, 0.0, 0.5, 0.5]);
    // Composited per drawing step, the layers fade on their own and no group forms.
    let specs = [("g", None, bounds, style("per-draw"))];
    let (context, node) = scene(&specs);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    assert_eq!(super::plan::own_effect(&painter, &node), None);
}

#[test]
fn a_group_filter_blurs_the_whole_subtree() {
    let specs = [
        (
            "g",
            None,
            [20.0, 20.0, 20.0, 20.0, 0.0],
            json!({"filter":{"kind":"filters",
            "operations":[{"kind":"blur","radius":{"kind":"length","value":3,"unit":"px"}}]}}),
        ),
        ("a", Some("g"), [20.0, 20.0, 20.0, 20.0, 0.0], red()),
    ];
    let out = draw(&specs, area(60.0, 60.0), 1.0);
    // Paint spreads past the child and its centre stays solid.
    assert!(at(&out, 17, 30)[3] > 0.05);
    assert!(at(&out, 30, 30)[3] > 0.99);
    assert_eq!(at(&out, 2, 2)[3], 0.0);
}

#[test]
fn an_edge_stretch_draws_the_subtree_out_to_the_whole_box() {
    // By the rule the end of the child, at 50 of 200, shows at 87.8.
    let specs = [
        (
            "g",
            None,
            [10.0, 10.0, 40.0, 200.0, 0.0],
            json!({"filter":{"kind":"filters",
            "operations":[{"kind":"edgeStretch","x":0,"y":0.5}]}}),
        ),
        ("a", Some("g"), [10.0, 10.0, 40.0, 50.0, 0.0], red()),
    ];
    for device in [1.0, 2.0] {
        let out = draw(&specs, area(60.0, 220.0), device);
        let shown = |row: f32| at(&out, (30.0 * device) as i32, (row * device) as i32)[3];
        assert_eq!([shown(9.0), shown(10.0), shown(96.0)], [0.0, 1.0, 1.0]);
        assert_eq!([shown(99.0), shown(205.0)], [0.0, 0.0]);
    }
}

#[test]
fn an_edge_extension_repeats_the_edge_of_the_subtree() {
    let side = |value: f64| json!({ "value": value, "unit": "px" });
    let filter = json!({ "filter": { "kind": "filters", "operations": [{
        "kind": "edgeExtend", "top": side(0.), "right": side(0.), "bottom": side(0.), "left": side(8.)
    }] } });
    let specs = [
        ("g", None, [20.0, 10.0, 30.0, 40.0, 0.0], filter),
        ("a", Some("g"), [20.0, 10.0, 5.0, 20.0, 0.0], red()),
    ];
    for device in [1.0, 2.0] {
        let out = draw(&specs, area(60.0, 60.0), device);
        let shown = |x: f32, y: f32| at(&out, (x * device) as i32, (y * device) as i32)[3];
        assert_eq!([shown(11.0, 15.0), shown(12.0, 15.0)], [0.0, 1.0]);
        assert_eq!([shown(12.0, 35.0), shown(26.0, 15.0)], [0.0, 0.0]);
    }
}

#[test]
fn a_group_mask_fades_the_whole_subtree() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 100.0, 10.0, 0.0],
            json!({"maskLayers":{"kind":"fillLayers",
            "layers":[{"paint":{"kind":"linearGradient","angle":90,
                "stops":[{"color":"#000000"},{"color":"#00000000"}]}}]}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 100.0, 10.0, 0.0], blue()),
    ];
    let out = draw(&specs, area(100.0, 10.0), 1.0);
    assert!(at(&out, 1, 5)[3] > 0.95);
    assert!((at(&out, 50, 5)[3] - 0.5).abs() < 0.03);
    assert!(at(&out, 98, 5)[3] < 0.05);
}

#[test]
fn shadows_borders_and_clips_are_drawn_in_paint_order() {
    let specs = [
        (
            "g",
            None,
            [10.0, 10.0, 40.0, 40.0, 2.0],
            json!({
            "opacity":{"kind":"number","value":0.5},
            "borderStyle":{"kind":"keyword","value":"solid"},
            "borderColor":{"kind":"color","value":"#000000"},
            "boxShadow":{"kind":"keyword","value":"6px 0px 0px 0px #00ff00"},
            "overflow":{"kind":"keyword","value":"hidden"},
            "backgroundColor":{"kind":"color","value":"#ffffff"}}),
        ),
        ("a", Some("g"), [30.0, 20.0, 40.0, 10.0, 0.0], red()),
    ];
    let out = draw(&specs, area(70.0, 60.0), 1.0);
    // Border, background, the child inside the clip, the shadow right of the box.
    assert_eq!(at(&out, 10, 30), [0.0, 0.0, 0.0, 0.5]);
    assert_eq!(at(&out, 20, 30), [0.5, 0.5, 0.5, 0.5]);
    assert_eq!(at(&out, 35, 25), [0.5, 0.0, 0.0, 0.5]);
    // The child is clipped at the padding box, so the shadow shows past the box.
    assert_eq!(at(&out, 53, 25), [0.0, 0.5, 0.0, 0.5]);
    assert_eq!(at(&out, 58, 25)[3], 0.0);
}

/// Android fades the content of a scrolled view, and not the background under it.
#[test]
fn an_edge_fade_leaves_the_own_background_of_the_box() {
    let white = json!({"backgroundColor":{"kind":"color","value":"#ffffff"}});
    let specs = [
        ("scroller", None, [0.0, 0.0, 10.0, 40.0, 0.0], white),
        ("a", Some("scroller"), [0.0, 0.0, 10.0, 40.0, 0.0], red()),
    ];
    let (context, mut node) = scene(&specs);
    node.edge_fade = Some(Box::new(dui_layout::EdgeFade {
        area: dui_layout::BoxArea {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 40.0,
        },
        bottom: 20.0,
        ..dui_layout::EdgeFade::default()
    }));
    let out = draw_tree((&context, &node), area(10.0, 40.0), 1.0, None, 1.0);
    assert_eq!(at(&out, 5, 10), [1.0, 0.0, 0.0, 1.0]);
    let halfway = at(&out, 5, 30);
    assert_eq!((halfway[0], halfway[3]), (1.0, 1.0));
    assert!((halfway[1] - 0.525).abs() < 0.01, "{halfway:?}");
}

/// Android draws the shadow of a see-through view behind the view: the shadow shows through
/// the whole group, and the opacity of the group fades it too.
#[test]
fn the_shadow_under_a_faded_group_shows_through_it() {
    let middle = |share: f64, fill: &str| {
        let raised = json!({
            "elevation":{"kind":"length","value":8,"unit":"px"},
            "elevationLight":{"kind":"keyword","value":"overhead"},
            "elevationUnderBox":{"kind":"keyword","value":"whole"},
            "backgroundColor":{"kind":"color","value":fill},
            "opacity":{"kind":"number","value":share}});
        let page = [0.0, 0.0, 120.0, 120.0, 0.0];
        let specs = [
            ("page", None, page, json!({})),
            ("g", Some("page"), [20.0, 20.0, 80.0, 80.0, 0.0], raised),
            ("a", Some("g"), [20.0, 20.0, 10.0, 10.0, 0.0], red()),
        ];
        let out = draw_on(&specs, area(120.0, 120.0), 1.0, Some(0xffffffff));
        at(&out, 60, 60)[0]
    };
    let shade = 1.0 - middle(1.0, "#ffffff00");
    assert!(shade > 0.2, "{shade}");
    let faded = middle(0.5, "#ffffff");
    assert!((faded - (1.0 - shade * 0.5 * 0.5)).abs() < 0.01, "{faded}");
}

/// A box with a decoration area looks like a box of that size: its shadow, border, round
/// corners, background and the cut of its content.
#[test]
fn a_box_paints_itself_on_its_decoration_area() {
    let look = json!({
        "opacity":{"kind":"number","value":0.5},
        "borderStyle":{"kind":"keyword","value":"solid"},
        "borderColor":{"kind":"color","value":"#000000"},
        "borderRadius":{"kind":"length","value":8,"unit":"px"},
        "boxShadow":{"kind":"keyword","value":"6px 0px 0px 0px #00ff00"},
        "overflow":{"kind":"keyword","value":"clip"},
        "backgroundColor":{"kind":"color","value":"#ffffff"}});
    let zero = json!({ "value": 0, "unit": "px" });
    let mut smaller = look.clone();
    smaller["#area"] = json!([0, 0, 30, 24]);
    smaller["decorationArea"] = json!({"kind":"clipShape","clips":[{"shape":{"inset":{
        "top":zero,"left":zero,"right":{"value":10,"unit":"px"},
        "bottom":{"value":16,"unit":"px"}}}}]});
    let picture = |size: [f64; 2], look: &Value| {
        let specs = [
            ("g", None, [10.0, 10.0, size[0], size[1], 2.0], look.clone()),
            ("a", Some("g"), [30.0, 20.0, 40.0, 30.0, 0.0], red()),
        ];
        draw(&specs, area(70.0, 60.0), 1.0).pixels
    };
    assert!(picture([40.0, 40.0], &smaller) == picture([30.0, 24.0], &look));
    assert!(picture([40.0, 40.0], &smaller) != picture([40.0, 40.0], &look));
}

#[test]
fn reflections_mirror_the_group_below_the_box() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({
            "reflection":{"kind":"reflection","direction":"below",
                "offset":{"value":2,"unit":"px"}},
            "backgroundColor":color("#0000ff")}),
        ),
        ("a", Some("g"), [0.0, 0.0, 10.0, 3.0, 0.0], red()),
    ];
    let out = draw(&specs, area(10.0, 30.0), 1.0);
    // The box: red over blue at the top.
    assert_eq!(at(&out, 5, 1), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(at(&out, 5, 8), [0.0, 0.0, 1.0, 1.0]);
    // The gap, then the flipped box: blue first, red at its far end.
    assert_eq!(at(&out, 5, 11)[3], 0.0);
    assert_eq!(at(&out, 5, 13), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(at(&out, 5, 20), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(at(&out, 5, 22)[3], 0.0);
}

#[test]
fn a_reflection_mask_lies_over_the_unflipped_box() {
    // A mask transparent at the top and opaque at the bottom of the box: after the
    // flip, the reflection is opaque next to the box and fades away from it.
    let specs = [(
        "g",
        None,
        [0.0, 0.0, 10.0, 10.0, 0.0],
        json!({
        "reflection":{"kind":"reflection","direction":"below",
            "offset":{"value":0,"unit":"px"},
            "mask":{"kind":"nineSlice",
                "source":{"kind":"linearGradient","angle":180,"stops":[
                    {"color":"#00000000"},{"color":"#000000"}]},
                "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                "outset":{"top":0,"right":0,"bottom":0,"left":0},
                "repeat":{"x":"stretch","y":"stretch"}}},
        "backgroundColor":color("#0000ff")}),
    )];
    let out = draw(&specs, area(10.0, 20.0), 1.0);
    let near = at(&out, 5, 10)[3];
    let far = at(&out, 5, 19)[3];
    assert!(near > 0.9, "near {near}");
    assert!(far < 0.1, "far {far}");
}

fn keyword(value: &str) -> Value {
    json!({"kind":"keyword","value":value})
}

#[test]
fn blend_modes_mix_with_the_isolated_group_behind_them() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"isolation":keyword("isolate"),"backgroundColor":color("#0000ff")}),
        ),
        (
            "a",
            Some("g"),
            [0.0, 0.0, 5.0, 10.0, 0.0],
            json!({"blendMode":keyword("screen"),"backgroundColor":color("#ff0000")}),
        ),
        (
            "b",
            Some("g"),
            [5.0, 0.0, 5.0, 10.0, 0.0],
            json!({"blendMode":keyword("multiply"),"backgroundColor":color("#ff00ff")}),
        ),
    ];
    let out = draw(&specs, area(10.0, 10.0), 1.0);
    // screen(blue, red) is magenta; multiply(blue, magenta) is blue.
    assert_eq!(at(&out, 2, 5), [1.0, 0.0, 1.0, 1.0]);
    assert_eq!(at(&out, 7, 5), [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn a_stacking_context_inside_isolates_the_blend_modes_in_it() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"isolation":keyword("isolate"),"backgroundColor":color("#0000ff")}),
        ),
        (
            "i",
            Some("g"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"isolation":keyword("isolate")}),
        ),
        (
            "a",
            Some("i"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"blendMode":keyword("screen"),"backgroundColor":color("#ff0000")}),
        ),
    ];
    let out = draw(&specs, area(10.0, 10.0), 1.0);
    // The red box mixes with the empty isolated group, so it stays red.
    assert_eq!(at(&out, 5, 5), [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_backdrop_blur_reads_only_the_backdrop_inside_the_box() {
    let specs = [
        ("g", None, [0.0, 0.0, 40.0, 10.0, 0.0], json!({})),
        ("s", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], red()),
        ("t", Some("g"), [20.0, 0.0, 2.0, 10.0, 0.0], blue()),
        (
            "f",
            Some("g"),
            [10.0, 0.0, 30.0, 10.0, 0.0],
            json!({"backdropBlur":{"kind":"length","value":2,"unit":"px"}}),
        ),
    ];
    let out = draw_on(&specs, area(40.0, 10.0), 1.0, Some(0xffffffff));
    // Beside the box the page is as painted.
    assert_eq!(at(&out, 5, 5), [1.0, 0.0, 0.0, 1.0]);
    // At the box edge, no red from beside the box bleeds in.
    let edge = at(&out, 10, 5);
    assert!(edge[1] > 0.99 && edge[2] > 0.99, "{edge:?}");
    // The blue stripe inside is spread out.
    let near = at(&out, 18, 5);
    assert!(near[0] < 0.99 && near[0] > 0.5, "{near:?}");
    let middle = at(&out, 20, 5);
    assert!(middle[0] > 0.2, "{middle:?}");
}

/// Filter Effects 2 §3: `backdrop-filter: invert(1) brightness(0.5)` and the other order.
#[test]
fn a_backdrop_goes_through_its_filters_in_their_order() {
    let behind = |operations: serde_json::Value| {
        let specs = [
            ("g", None, [0.0, 0.0, 20.0, 10.0, 0.0], json!({})),
            ("s", Some("g"), [0.0, 0.0, 20.0, 10.0, 0.0], red()),
            (
                "f",
                Some("g"),
                [10.0, 0.0, 10.0, 10.0, 0.0],
                json!({"backdropBlur":{"kind":"filters","operations":operations}}),
            ),
        ];
        let out = draw_on(&specs, area(20.0, 10.0), 1.0, Some(0xffffffff));
        assert_eq!(at(&out, 5, 5), [1.0, 0.0, 0.0, 1.0]);
        at(&out, 15, 5).map(|part| (part * 10.0).round() / 10.0)
    };
    let invert = json!({"kind":"invert","amount":1});
    let darker = json!({"kind":"brightness","amount":0.5});
    assert_eq!(behind(json!([invert, darker])), [0.0, 0.5, 0.5, 1.0]);
    assert_eq!(behind(json!([darker, invert])), [0.5, 1.0, 1.0, 1.0]);
}

/// Flutter `RawMagnifier(magnificationScale: 2, focalPointOffset: Offset(-20, 0))`.
#[test]
fn a_lens_shows_what_is_beside_it_twice_as_large() {
    let px = |value: f64| json!({"kind":"length","value":value,"unit":"px"});
    let specs = [
        ("g", None, [0.0, 0.0, 40.0, 10.0, 0.0], json!({})),
        ("t", Some("g"), [8.0, 0.0, 4.0, 10.0, 0.0], blue()),
        (
            "f",
            Some("g"),
            [20.0, 0.0, 20.0, 10.0, 0.0],
            json!({"lensMagnification":{"kind":"number","value":2}, "lensFocusOffsetX": px(-20.0)}),
        ),
    ];
    let out = draw_on(&specs, area(40.0, 10.0), 1.0, Some(0xffffffff));
    let blue_at = |x: i32| at(&out, x, 5)[0] < 0.5;
    // The stripe of 4 pixels stays where it is and is 8 wide around the middle of the lens.
    let shown: Vec<i32> = (0..40).filter(|x| blue_at(*x)).collect();
    assert_eq!(shown, (8..12).chain(26..34).collect::<Vec<_>>());
}

#[test]
fn groups_start_where_the_backdrop_is_bounded() {
    let model = |root: Value| json!({"components":[{"root": root}]});
    let tree = json!({"id":"g","kind":"element","x":0.0,"y":0.0,"width":10.0,"height":10.0,
        "children":[{"id":"a","kind":"element","x":0.0,"y":0.0,"width":5.0,"height":5.0,
            "children":[]}]});
    let node: BoxNode = serde_json::from_value(tree).expect("tree");
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let case = |outer: Value, inner: Value| {
        let root = json!({"kind":"element","id":"g","tag":"div","style":outer,
            "children":[{"kind":"element","id":"a","tag":"div","style":inner,
                "children":[]}]});
        let context =
            crate::shared::node_styles::shared_paint_context(&model(root), &env).expect("context");
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        effect(&painter, &node)
    };
    let blend = json!([{"property":"blendMode","value":keyword("multiply")}]);
    let blur = json!([{"property":"backdropBlur",
        "value":{"kind":"length","value":2,"unit":"px"}}]);
    let isolate = json!([{"property":"isolation","value":keyword("isolate")}]);
    let opacity = json!([{"property":"opacity","value":{"kind":"number","value":0.5}}]);
    // A stacking context isolates a blend mode, but is no backdrop root.
    assert_eq!(case(isolate.clone(), blend.clone()), Some("blendMode"));
    assert_eq!(case(isolate, blur.clone()), None);
    assert_eq!(case(json!([]), blend), None);
    assert_eq!(case(opacity.clone(), blur), Some("opacity"));
    // Opacity composited per drawing step fades each step on the GPU path, no group
    // (Android `View.hasOverlappingRendering()` false).
    let per_draw = json!([{"property":"opacity","value":{"kind":"number","value":0.5}},
        {"property":"opacityCompositing","value":keyword("per-draw")}]);
    assert_eq!(case(per_draw, json!([])), None);
    assert_eq!(case(opacity, json!([])), Some("opacity"));
}

#[test]
fn a_mask_border_masks_the_box_and_its_content() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 100.0, 10.0, 0.0],
            json!({
            "maskBorder":{"kind":"nineSlice",
                "source":{"kind":"linearGradient","angle":90,"stops":[
                    {"color":"#000000"},{"color":"#00000000"}]},
                "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                "outset":{"top":0,"right":0,"bottom":0,"left":0},
                "repeat":{"x":"stretch","y":"stretch"}}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 100.0, 10.0, 0.0], blue()),
    ];
    let out = draw(&specs, area(100.0, 10.0), 1.0);
    assert!(at(&out, 1, 5)[3] > 0.95);
    assert!(at(&out, 98, 5)[3] < 0.05);
}

#[test]
fn controls_and_unread_paint_keep_the_gpu_path() {
    let model = json!({"components":[{"root":{"kind":"element","id":"g","tag":"div",
        "style":[{"property":"opacity","value":{"kind":"number","value":0.5}}],
        "children":[{"kind":"element","id":"i","tag":"input","children":[]}]}}]});
    let env = crate::RenderEnv::default();
    let context = crate::shared::node_styles::shared_paint_context(&model, &env).expect("context");
    let node: BoxNode = serde_json::from_value(json!({"id":"g","kind":"element",
    "x":0.0,"y":0.0,"width":10.0,"height":10.0,"children":[
        {"id":"i","kind":"element","x":0.0,"y":0.0,"width":5.0,"height":5.0,"children":[]}
    ]}))
    .expect("tree");
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    assert_eq!(effect(&painter, &node), Some("opacity"));
    let of = Painted {
        node: &node,
        opacity: 0.5,
    };
    let steps = crate::paint_order::order_inside(&painter, of);
    assert!(refusal(&painter, &of, &steps).is_some());
    let leaf: BoxNode = serde_json::from_value(json!({"id":"i","kind":"element",
        "x":0.0,"y":0.0,"width":5.0,"height":5.0,"children":[]}))
    .expect("leaf");
    assert_eq!(effect(&painter, &leaf), None);
}

fn kw(value: &str) -> Value {
    json!({"kind":"keyword","value":value})
}

fn cyan_multiply() -> Value {
    json!({"backgroundColor":color("#00ffff"),"blendMode":kw("multiply")})
}

fn near(pixel: Pixel, expected: Pixel) -> bool {
    pixel
        .iter()
        .zip(expected)
        .all(|(value, expected)| (value - expected).abs() < 0.02)
}

#[test]
fn an_overflow_clip_keeps_the_backdrop_of_the_blend_modes_inside() {
    // groups-0, reports-1: the clipped children start from what is painted below.
    for radius in [0.0, 4.0] {
        let specs = [
            (
                "g",
                None,
                [0.0, 0.0, 20.0, 20.0, 0.0],
                json!({"isolation":kw("isolate")}),
            ),
            (
                "c",
                Some("g"),
                [0.0, 0.0, 20.0, 20.0, 0.0],
                json!({"overflow":kw("hidden"),"backgroundColor":color("#ffff00"),
                    "borderRadius":{"kind":"length","value":radius,"unit":"px"}}),
            ),
            ("b", Some("c"), [5.0, 5.0, 10.0, 10.0, 0.0], cyan_multiply()),
        ];
        let out = draw(&specs, area(20.0, 20.0), 1.0);
        assert!(
            near(at(&out, 10, 10), [0.0, 1.0, 0.0, 1.0]),
            "{:?}",
            at(&out, 10, 10)
        );
        assert!(near(at(&out, 2, 10), [1.0, 1.0, 0.0, 1.0]));
    }
}

#[test]
fn an_overflow_clip_keeps_the_backdrop_of_the_backdrop_filters_inside() {
    let specs = [
        ("p", None, [0.0, 0.0, 40.0, 10.0, 0.0], json!({})),
        (
            "c",
            Some("p"),
            [0.0, 0.0, 40.0, 10.0, 0.0],
            json!({"overflow":kw("hidden")}),
        ),
        ("r", Some("c"), [0.0, 0.0, 20.0, 10.0, 0.0], red()),
        ("l", Some("c"), [20.0, 0.0, 20.0, 10.0, 0.0], blue()),
        (
            "b",
            Some("c"),
            [10.0, 0.0, 20.0, 10.0, 0.0],
            json!({"backdropBlur":{"kind":"length","value":3,"unit":"px"}}),
        ),
    ];
    let out = draw_on(&specs, area(40.0, 10.0), 1.0, Some(0xffffffff));
    let middle = at(&out, 20, 5);
    assert!(middle[0] > 0.2 && middle[2] > 0.2, "{middle:?}");
}

#[test]
fn text_runs_take_no_box_effects_of_their_parent() {
    // groups-2, reports-0: a text run beside an element in a flex box lists its
    // parent's values, but the parent's opacity applies once.
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 20.0, 10.0, 0.0],
            json!({"display":kw("flex"),"opacity":{"kind":"number","value":0.5},
                "maskLayers":{"kind":"fillLayers","layers":[{"paint":{"kind":"linearGradient",
                    "angle":90,"stops":[{"color":"#000000"},{"color":"#000000"}]}}]}}),
        ),
        (
            "t",
            Some("g"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"#text":true}),
        ),
        ("i", Some("g"), [10.0, 0.0, 10.0, 10.0, 0.0], blue()),
    ];
    let out = draw(&specs, area(20.0, 10.0), 1.0);
    assert!(
        near(at(&out, 5, 5), [0.0, 0.0, 0.0, 0.5]),
        "{:?}",
        at(&out, 5, 5)
    );
    assert!(near(at(&out, 15, 5), [0.0, 0.0, 0.5, 0.5]));
}

#[test]
fn isolation_is_the_stacking_context_the_paint_order_uses() {
    // groups-4 and groups-9: a flex item with a z-index and layout or paint containment
    // isolate the blend modes inside; a container type does not.
    let case = |outer: Value, inner: Value| {
        let specs = [
            ("r", None, [0.0, 0.0, 20.0, 20.0, 0.0], outer),
            ("z", Some("r"), [0.0, 0.0, 20.0, 20.0, 0.0], inner),
            ("b", Some("z"), [5.0, 5.0, 10.0, 10.0, 0.0], cyan_multiply()),
        ];
        let (context, node) = scene(&specs);
        let env = crate::RenderEnv::default();
        let coverage = crate::shared::text_runs::GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        effect(&painter, &node.children[0])
    };
    let flex = json!({"display":kw("flex")});
    let z = json!({"zIndex":{"kind":"number","value":1}});
    assert_eq!(case(flex, z.clone()), Some("blendMode"));
    assert_eq!(case(json!({}), z), None);
    for kinds in ["layout", "paint", "layout style paint", "size layout"] {
        let contained = json!({"containment":kw(kinds)});
        assert_eq!(case(json!({}), contained), Some("blendMode"), "{kinds}");
    }
    let auto = json!({"contentVisibility":kw("auto")});
    assert_eq!(case(json!({}), auto), Some("blendMode"));
    for kinds in ["size", "style"] {
        assert_eq!(
            case(json!({}), json!({"containment":kw(kinds)})),
            None,
            "{kinds}"
        );
    }
    assert_eq!(case(json!({}), json!({"containerType":kw("size")})), None);
}

#[test]
fn extents_stop_at_overflow_clips() {
    // groups-5: a wide row inside a clipped, masked box does not enlarge its raster.
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 100.0, 10.0, 0.0],
            json!({"overflow":kw("hidden"),"opacity":{"kind":"number","value":0.9}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 6000.0, 10.0, 0.0], blue()),
    ];
    let (context, node) = scene(&specs);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    let [Step::Group(of, _, inner)] = &steps[..] else {
        panic!("one group");
    };
    assert_eq!(extent(&painter, of.node, inner), area(100.0, 10.0));
}

#[test]
fn groups_draw_the_steps_of_the_paint_order() {
    // reports-5: the text is over a negative layer, and z-index orders one context
    // across plain wrappers.
    let text = [
        (
            "g",
            None,
            [0.0, 0.0, 20.0, 10.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5},"position":kw("relative"),
                "#lines":[[null,0,0,10,10]]}),
        ),
        (
            "r",
            Some("g"),
            [0.0, 0.0, 20.0, 10.0, 0.0],
            json!({"position":kw("absolute"),"zIndex":{"kind":"number","value":-1},
                "backgroundColor":color("#ff0000")}),
        ),
    ];
    let out = draw(&text, area(20.0, 10.0), 1.0);
    assert!(
        near(at(&out, 5, 5), [0.0, 0.0, 0.0, 0.5]),
        "{:?}",
        at(&out, 5, 5)
    );
    assert!(near(at(&out, 15, 5), [0.5, 0.0, 0.0, 0.5]));
    let absolute = |z: f64, paint: Value| {
        let mut values = paint;
        values["position"] = kw("absolute");
        values["zIndex"] = json!({"kind":"number","value":z});
        values
    };
    let wrapped = [
        (
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("w", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], json!({})),
        (
            "a",
            Some("w"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            absolute(10.0, red()),
        ),
        (
            "b",
            Some("g"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            absolute(5.0, blue()),
        ),
    ];
    let out = draw(&wrapped, area(10.0, 10.0), 1.0);
    assert!(
        near(at(&out, 5, 5), [0.5, 0.0, 0.0, 0.5]),
        "{:?}",
        at(&out, 5, 5)
    );
    let positioned = [
        (
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], {
            let mut values = red();
            values["position"] = kw("absolute");
            values
        }),
        ("b", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], blue()),
    ];
    let out = draw(&positioned, area(10.0, 10.0), 1.0);
    assert!(
        near(at(&out, 5, 5), [0.5, 0.0, 0.0, 0.5]),
        "{:?}",
        at(&out, 5, 5)
    );
}

#[test]
fn invisible_descendants_neither_refuse_nor_draw() {
    // reports-8: a closed menu with a control inside keeps the group drawable.
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], red()),
        (
            "h",
            Some("g"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.0}}),
        ),
        (
            "i",
            Some("h"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"#tag":"input"}),
        ),
    ];
    assert_eq!(refused(&specs), None);
    let out = draw(&specs, area(10.0, 10.0), 1.0);
    assert!(near(at(&out, 5, 5), [0.5, 0.0, 0.0, 0.5]));
}

#[test]
fn an_empty_box_still_casts_its_shadow_and_outline() {
    // reports-9: a zero-sized glow inside a group.
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 60.0, 30.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        (
            "s",
            Some("g"),
            [15.0, 15.0, 0.0, 0.0, 0.0],
            json!({"boxShadow":kw("0 0 0 10px #ff0000")}),
        ),
        (
            "o",
            Some("g"),
            [45.0, 15.0, 0.0, 0.0, 0.0],
            json!({"outlineStyle":kw("solid"),"outlineColor":color("#0000ff"),
                "outlineWidth":{"kind":"length","value":10,"unit":"px"}}),
        ),
    ];
    let out = draw(&specs, area(60.0, 30.0), 1.0);
    assert!(
        near(at(&out, 10, 10), [0.5, 0.0, 0.0, 0.5]),
        "{:?}",
        at(&out, 10, 10)
    );
    assert!(
        near(at(&out, 40, 10), [0.0, 0.0, 0.5, 0.5]),
        "{:?}",
        at(&out, 40, 10)
    );
}

#[test]
fn the_mask_lies_over_the_box_and_its_reflection() {
    // groups-7: an opaque mask over the border box hides the reflection below it.
    let specs = [(
        "g",
        None,
        [0.0, 0.0, 10.0, 10.0, 0.0],
        json!({"backgroundColor":color("#ff0000"),
            "reflection":{"kind":"reflection","direction":"below","offset":{"value":0,"unit":"px"}},
            "maskLayers":{"kind":"fillLayers","layers":[{"paint":{"kind":"linearGradient",
                "angle":180,"stops":[{"color":"#000000"},{"color":"#000000"}]}}]}}),
    )];
    let out = draw(&specs, area(10.0, 30.0), 1.0);
    assert!(near(at(&out, 5, 5), [1.0, 0.0, 0.0, 1.0]));
    assert_eq!(at(&out, 5, 15)[3], 0.0);
}

#[test]
fn nested_filters_blur_what_lies_past_the_group_raster() {
    // groups-1: a blurred child larger than its clipped parent stays solid to the edge.
    let specs = [
        (
            "g",
            None,
            [40.0, 40.0, 100.0, 60.0, 0.0],
            json!({"overflow":kw("hidden"),"opacity":{"kind":"number","value":0.99}}),
        ),
        (
            "a",
            Some("g"),
            [0.0, 0.0, 180.0, 140.0, 0.0],
            json!({"backgroundColor":color("#0000ff"),"filter":{"kind":"filters",
                "operations":[{"kind":"blur","radius":{"kind":"length","value":10,"unit":"px"}}]}}),
        ),
    ];
    let out = draw(&specs, area(180.0, 140.0), 1.0);
    assert!(at(&out, 40, 70)[3] > 0.97, "{:?}", at(&out, 40, 70));
    assert_eq!(at(&out, 20, 70)[3], 0.0);
}

#[test]
fn masks_are_evaluated_in_model_pixels_at_every_zoom() {
    // groups-8, reports-7: a 100px stop on a 200px box covers half of it at any zoom.
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 200.0, 10.0, 0.0],
            json!({"maskLayers":{"kind":"fillLayers","layers":[{"paint":{"kind":"linearGradient",
                "angle":90,"stops":[{"color":"#000000","start":{"value":100,"unit":"px"}},
                {"color":"#00000000","start":{"value":100,"unit":"px"}}]}}]}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 200.0, 10.0, 0.0], blue()),
    ];
    for zoom in [1.0, 0.5] {
        let out = draw_scene(&specs, area(200.0 * zoom, 10.0 * zoom), 1.0, None, zoom);
        let visible = (40.0 * zoom) as i32;
        let hidden = (140.0 * zoom) as i32;
        let row = (5.0 * zoom) as i32;
        assert!(at(&out, visible, row)[3] > 0.99, "{zoom}");
        assert_eq!(at(&out, hidden, row)[3], 0.0, "{zoom}");
    }
}

#[test]
fn inline_boxes_are_drawn_with_their_text_inside_a_group() {
    // groups-3, reports-2: the multiply span's text blends with the block's yellow.
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 20.0, 10.0, 0.0],
            json!({"isolation":kw("isolate")}),
        ),
        (
            "p",
            Some("g"),
            [0.0, 0.0, 20.0, 10.0, 0.0],
            json!({"backgroundColor":color("#ffff00"),"#lines":[["st",0,0,10,10]]}),
        ),
        (
            "s",
            Some("p"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"#tag":"span","display":kw("inline"),"blendMode":kw("multiply"),
                "color":color("#00ffff"),"#inline":[[0,0,10,10]]}),
        ),
        (
            "st",
            Some("s"),
            [0.0, 0.0, 10.0, 10.0, 0.0],
            json!({"#text":true,"#nobox":true}),
        ),
    ];
    let out = draw(&specs, area(20.0, 10.0), 1.0);
    assert!(
        near(at(&out, 5, 5), [0.0, 1.0, 0.0, 1.0]),
        "{:?}",
        at(&out, 5, 5)
    );
    assert!(near(at(&out, 15, 5), [1.0, 1.0, 0.0, 1.0]));
}

#[test]
fn inline_box_paint_the_group_cannot_draw_is_reported() {
    // reports-3, reports-4: a decorated translucent badge is drawn, the outline of a
    // wrapped inline box is not.
    let span = |values: Value, fragments: Value| {
        let mut values = values;
        values["#tag"] = json!("span");
        values["display"] = kw("inline");
        values["#inline"] = fragments;
        [
            (
                "p",
                None,
                [0.0, 0.0, 20.0, 20.0, 0.0],
                json!({"#lines":[["st",0,0,10,10]]}),
            ),
            ("s", Some("p"), [0.0, 0.0, 20.0, 20.0, 0.0], values),
            (
                "st",
                Some("s"),
                [0.0, 0.0, 10.0, 10.0, 0.0],
                json!({"#text":true,"#nobox":true}),
            ),
        ]
    };
    let one = json!([[0, 0, 10, 10]]);
    let badge = span(
        json!({"opacity":{"kind":"number","value":0.5},"backgroundColor":color("#ff0000")}),
        one.clone(),
    );
    assert_eq!(refused(&badge), None);
    // Without a decoration the block fades the text itself; no group is needed.
    let plain = span(json!({"opacity":{"kind":"number","value":0.5}}), one);
    let (context, node) = scene(&plain);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    assert_eq!(effect(&painter, &node.children[0]), None);
    let outlined = span(
        json!({"opacity":{"kind":"number","value":0.5},"outlineStyle":kw("solid"),
            "outlineWidth":{"kind":"length","value":2,"unit":"px"}}),
        json!([[0, 0, 10, 10], [0, 10, 10, 10]]),
    );
    assert!(refused(&outlined).is_some());
}

#[test]
fn group_keys_do_not_change_when_the_page_pans() {
    // groups-6: keys are relative to the raster and quantised.
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 30.0, 30.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("a", Some("g"), [3.3, 4.7, 10.1, 10.0, 0.0], red()),
    ];
    let (context, node) = scene(&specs);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let key = |dx: f32, dy: f32| {
        let mut moved = node.clone();
        crate::shared::projection::project(&mut moved, point(px(dx), px(dy)), 0.37);
        let mut out = String::new();
        describe(&painter, &moved, point(px(dx), px(dy)), None, &mut out);
        out
    };
    assert_eq!(key(0.0, 0.0), key(123.456, -78.9));
}

/// A transform that scales by `k` and moves by `(x, y)`, or rotates by 90 degrees.
fn transform(k: f64, x: f64, y: f64, rotate: bool) -> Value {
    let local = if rotate {
        [
            [0.0, -1.0, 0.0, x],
            [1.0, 0.0, 0.0, y],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    } else {
        [
            [k, 0.0, 0.0, x],
            [0.0, k, 0.0, y],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    };
    json!({"local":local,"page":[[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]],
        "pageDepth":[[1.0,0.0,0.0,0.0],[0.0,1.0,0.0,0.0],[0.0,0.0,1.0,0.0],[0.0,0.0,0.0,1.0]]})
}

#[test]
fn moved_and_equally_scaled_boxes_are_drawn_inside_a_group() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 40.0, 40.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("a", Some("g"), [0.0, 0.0, 10.0, 10.0, 0.0], red()),
    ];
    let (context, mut node) = scene(&specs);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    node.children[0].transform =
        Some(serde_json::from_value(transform(2.0, 10.0, 10.0, false)).expect("transform"));
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    let [Step::Group(of, _, inner)] = &steps[..] else {
        panic!("one group");
    };
    assert_eq!(refusal(&painter, of, inner), None);
    let mut out = Raster::new(area(40.0, 40.0), 1.0).expect("raster");
    let drawer = Drawer {
        painter: &painter,
        shift: point(px(0.0), px(0.0)),
        page: None,
        cull: None,
        resampled: false,
    };
    drawer
        .group(&mut out, of, inner, None, &mut Blocks)
        .expect("drawn");
    // The red box now covers 10..30 in both axes.
    assert!(near(at(&out, 5, 5), [0.0; 4]));
    assert!(near(at(&out, 20, 20), [0.5, 0.0, 0.0, 0.5]));
    assert!(near(at(&out, 28, 12), [0.5, 0.0, 0.0, 0.5]));
    assert!(near(at(&out, 32, 20), [0.0; 4]));
    let moved = inner
        .iter()
        .find(|step| matches!(step, Step::Group(..)))
        .expect("the moved box");
    assert_eq!(
        step_area(&painter, moved),
        Bounds {
            origin: point(px(10.0), px(10.0)),
            size: size(px(20.0), px(20.0)),
        }
    );
}

/// A comparison scene: name, boxes, size, and the same boxes as CSS.
type Scene = (&'static str, Vec<Spec<'static>>, f32, f32, &'static str);

fn color(value: &str) -> Value {
    json!({"kind":"color","value":value})
}

fn opacity(value: f64) -> Value {
    json!({"kind":"number","value":value})
}

/// Every comparison scene.
pub(in crate::shared) fn scenes() -> Vec<Scene> {
    [
        opacity_scenes(),
        filter_scenes(),
        mask_border_scenes(),
        mask_scenes(),
        backdrop_scenes(),
    ]
    .concat()
}

/// Groups faded as one picture.
fn opacity_scenes() -> Vec<Scene> {
    vec![
        (
            "opacity-overlap",
            vec![
                (
                    "g",
                    None,
                    [10.0, 10.0, 140.0, 60.0, 0.0],
                    json!({"opacity":opacity(0.5)}),
                ),
                ("a", Some("g"), [10.0, 10.0, 90.0, 60.0, 0.0], red()),
                ("b", Some("g"), [60.0, 10.0, 90.0, 60.0, 0.0], blue()),
            ],
            160.0,
            80.0,
            r#"<div style="position:absolute;left:10px;top:10px;width:140px;height:60px;opacity:.5"><div style="position:absolute;left:0;top:0;width:90px;height:60px;background:#f00"></div><div style="position:absolute;left:50px;top:0;width:90px;height:60px;background:#00f"></div></div>"#,
        ),
        (
            "opacity-card",
            vec![
                (
                    "g",
                    None,
                    [20.0, 20.0, 160.0, 90.0, 1.0],
                    json!({
                    "opacity":opacity(0.6),
                    "backgroundColor":color("#ffffff"),
                    "borderStyle":keyword("solid"),
                    "borderColor":color("#999999"),
                    "borderRadius":{"kind":"length","value":12,"unit":"px"},
                    "boxShadow":keyword("0px 4px 12px 0px #0000004d"),
                    "overflow":keyword("hidden")}),
                ),
                (
                    "a",
                    Some("g"),
                    [40.0, 40.0, 70.0, 50.0, 0.0],
                    json!({
                    "backgroundColor":color("#22aa55"),
                    "borderRadius":{"kind":"length","value":8,"unit":"px"}}),
                ),
                (
                    "b",
                    Some("g"),
                    [80.0, 60.0, 120.0, 70.0, 0.0],
                    json!({
                    "backgroundColor":color("#3355ff"),
                    "borderRadius":{"kind":"length","value":8,"unit":"px"}}),
                ),
            ],
            200.0,
            140.0,
            r#"<div style="position:absolute;left:20px;top:20px;width:158px;height:88px;opacity:.6;background:#fff;border:1px solid #999;border-radius:12px;box-shadow:0 4px 12px rgba(0,0,0,.3);overflow:hidden"><div style="position:absolute;left:19px;top:19px;width:70px;height:50px;background:#22aa55;border-radius:8px"></div><div style="position:absolute;left:59px;top:39px;width:120px;height:70px;background:#3355ff;border-radius:8px"></div></div>"#,
        ),
    ]
}

/// Groups drawn through a filter.
fn filter_scenes() -> Vec<Scene> {
    vec![
        (
            "filter-blur",
            vec![
                (
                    "g",
                    None,
                    [30.0, 30.0, 140.0, 80.0, 0.0],
                    json!({"filter":{"kind":"filters",
                    "operations":[{"kind":"blur","radius":{"kind":"length","value":4,"unit":"px"}}]}}),
                ),
                ("a", Some("g"), [30.0, 30.0, 80.0, 80.0, 0.0], red()),
                ("b", Some("g"), [90.0, 50.0, 80.0, 40.0, 0.0], blue()),
            ],
            200.0,
            140.0,
            r#"<div style="position:absolute;left:30px;top:30px;width:140px;height:80px;filter:blur(4px)"><div style="position:absolute;left:0;top:0;width:80px;height:80px;background:#f00"></div><div style="position:absolute;left:60px;top:20px;width:80px;height:40px;background:#00f"></div></div>"#,
        ),
        (
            "filter-drop-shadow",
            vec![
                (
                    "g",
                    None,
                    [30.0, 30.0, 140.0, 80.0, 0.0],
                    json!({"filter":{"kind":"filters",
                    "operations":[{"kind":"dropShadow",
                        "x":{"value":6,"unit":"px"},
                        "y":{"value":6,"unit":"px"},
                        "blur":{"kind":"length","value":3,"unit":"px"},
                        "color":"#00000099"}]}}),
                ),
                (
                    "a",
                    Some("g"),
                    [30.0, 30.0, 60.0, 60.0, 0.0],
                    json!({
                    "backgroundColor":color("#ffaa00"),
                    "borderRadius":{"kind":"length","value":30,"unit":"px"}}),
                ),
                ("b", Some("g"), [80.0, 50.0, 90.0, 40.0, 0.0], blue()),
            ],
            200.0,
            140.0,
            r#"<div style="position:absolute;left:30px;top:30px;width:140px;height:80px;filter:drop-shadow(6px 6px 3px rgba(0,0,0,.6))"><div style="position:absolute;left:0;top:0;width:60px;height:60px;background:#fa0;border-radius:30px"></div><div style="position:absolute;left:50px;top:20px;width:90px;height:40px;background:#00f"></div></div>"#,
        ),
    ]
}

/// Groups with a nine-slice mask, on themselves or on their reflection.
fn mask_border_scenes() -> Vec<Scene> {
    vec![
        (
            "mask-border",
            vec![
                (
                    "g",
                    None,
                    [20.0, 20.0, 160.0, 80.0, 0.0],
                    json!({
                    "maskBorder":{"kind":"nineSlice",
                        "source":{"kind":"radialGradient","shape":"ellipse","extent":"farthestCorner","center":{"x":{"alignment":0.5},"y":{"alignment":0.5}},"stops":[
                            {"color":"#000000"},{"color":"#00000000"}]},
                        "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                        "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                        "outset":{"top":0,"right":0,"bottom":0,"left":0},
                        "repeat":{"x":"stretch","y":"stretch"}},
                    "backgroundColor":color("#3355ff")}),
                ),
                ("a", Some("g"), [40.0, 40.0, 60.0, 40.0, 0.0], red()),
            ],
            200.0,
            120.0,
            r#"<div style="position:absolute;left:20px;top:20px;width:160px;height:80px;background:#3355ff;-webkit-mask-box-image:radial-gradient(#000,transparent)"><div style="position:absolute;left:20px;top:20px;width:60px;height:40px;background:#f00"></div></div>"#,
        ),
        (
            "reflection",
            vec![
                (
                    "g",
                    None,
                    [20.0, 10.0, 160.0, 50.0, 0.0],
                    json!({
                    "reflection":{"kind":"reflection","direction":"below",
                        "offset":{"value":4,"unit":"px"},
                        "mask":{"kind":"nineSlice",
                            "source":{"kind":"linearGradient","angle":180,"stops":[
                                {"color":"#00000000"},{"color":"#000000aa"}]},
                            "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
                            "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
                            "outset":{"top":0,"right":0,"bottom":0,"left":0},
                            "repeat":{"x":"stretch","y":"stretch"}}},
                    "backgroundColor":color("#22aa55")}),
                ),
                ("a", Some("g"), [30.0, 15.0, 60.0, 25.0, 0.0], red()),
            ],
            200.0,
            120.0,
            r#"<div style="position:absolute;left:20px;top:10px;width:160px;height:50px;background:#22aa55;-webkit-box-reflect:below 4px linear-gradient(transparent,#000000aa)"><div style="position:absolute;left:10px;top:5px;width:60px;height:25px;background:#f00"></div></div>"#,
        ),
    ]
}

/// Groups with a mask layer or that keep blending inside.
fn mask_scenes() -> Vec<Scene> {
    vec![
        (
            "mask-fade",
            vec![
                (
                    "g",
                    None,
                    [10.0, 10.0, 180.0, 60.0, 0.0],
                    json!({"maskLayers":{"kind":"fillLayers",
                    "layers":[{"paint":{"kind":"linearGradient","angle":90,
                        "stops":[{"color":"#000000"},{"color":"#00000000"}]}}]}}),
                ),
                ("a", Some("g"), [10.0, 10.0, 180.0, 30.0, 0.0], red()),
                ("b", Some("g"), [10.0, 40.0, 180.0, 30.0, 0.0], blue()),
            ],
            200.0,
            80.0,
            r#"<div style="position:absolute;left:10px;top:10px;width:180px;height:60px;mask-image:linear-gradient(90deg,#000,transparent)"><div style="height:30px;background:#f00"></div><div style="height:30px;background:#00f"></div></div>"#,
        ),
        (
            "blend-isolated",
            vec![
                (
                    "g",
                    None,
                    [10.0, 10.0, 180.0, 60.0, 0.0],
                    json!({"isolation":{"kind":"keyword","value":"isolate"},
                        "backgroundColor":color("#3366ff")}),
                ),
                (
                    "a",
                    Some("g"),
                    [30.0, 20.0, 60.0, 40.0, 0.0],
                    json!({"blendMode":{"kind":"keyword","value":"multiply"},
                        "backgroundColor":color("#ffcc00")}),
                ),
                (
                    "b",
                    Some("g"),
                    [110.0, 20.0, 60.0, 40.0, 0.0],
                    json!({"blendMode":{"kind":"keyword","value":"screen"},
                        "backgroundColor":color("#ff3300")}),
                ),
            ],
            200.0,
            80.0,
            r#"<div style="position:absolute;left:10px;top:10px;width:180px;height:60px;isolation:isolate;background:#3366ff"><div style="position:absolute;left:20px;top:10px;width:60px;height:40px;mix-blend-mode:multiply;background:#ffcc00"></div><div style="position:absolute;left:100px;top:10px;width:60px;height:40px;mix-blend-mode:screen;background:#ff3300"></div></div>"#,
        ),
    ]
}

/// Boxes that blur the page behind them.
fn backdrop_scenes() -> Vec<Scene> {
    vec![(
        "page-backdrop-blur",
        vec![
            ("g", None, [0.0, 0.0, 200.0, 80.0, 0.0], json!({})),
            ("s1", Some("g"), [20.0, 0.0, 12.0, 80.0, 0.0], red()),
            ("s2", Some("g"), [70.0, 0.0, 12.0, 80.0, 0.0], blue()),
            ("s3", Some("g"), [120.0, 0.0, 12.0, 80.0, 0.0], red()),
            (
                "f",
                Some("g"),
                [40.0, 15.0, 120.0, 50.0, 0.0],
                json!({"backdropBlur":{"kind":"length","value":6,"unit":"px"},
                        "borderRadius":{"kind":"length","value":10,"unit":"px"},
                        "backgroundColor":color("#ffffff33")}),
            ),
        ],
        200.0,
        80.0,
        r#"<div style="position:absolute;inset:0"><div style="position:absolute;left:20px;width:12px;height:80px;background:#f00"></div><div style="position:absolute;left:70px;width:12px;height:80px;background:#00f"></div><div style="position:absolute;left:120px;width:12px;height:80px;background:#f00"></div><div style="position:absolute;left:40px;top:15px;width:120px;height:50px;border-radius:10px;backdrop-filter:blur(6px);background:#ffffff33"></div></div>"#,
    )]
}

/// Writes the comparison scenes as PNG files and an HTML page that shows each next to
/// the same CSS into `DUI_GROUP_PNG_DIR`.
#[test]
#[ignore = "writes comparison images on request"]
fn write_comparison_images() {
    let Some(dir) = std::env::var_os("DUI_GROUP_PNG_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let mut rows = String::new();
    for (name, specs, width, height, html) in scenes() {
        // Page scenes draw the page root over a white canvas.
        let canvas = name.starts_with("page-").then_some(0xffffffff);
        let out = draw_on(&specs, area(width, height), 2.0, canvas);
        let mut bytes = Vec::new();
        for pixel in &out.pixels {
            let alpha = pixel[3];
            let straight = |value: f32| {
                if alpha <= 0.0 {
                    0
                } else {
                    ((value / alpha).clamp(0.0, 1.0) * 255.0).round() as u8
                }
            };
            bytes.extend([
                straight(pixel[0]),
                straight(pixel[1]),
                straight(pixel[2]),
                (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }
        let image =
            image::RgbaImage::from_raw(out.width as u32, out.height as u32, bytes).expect("image");
        image.save(dir.join(format!("{name}.png"))).expect("saved");
        rows.push_str(&format!(
            "<tr><th>{name}</th><td><div class=\"stage\" style=\"width:{width}px;height:{height}px\">{html}</div></td>\
             <td><img src=\"{name}.png\" width=\"{width}\" height=\"{height}\"></td></tr>\n"
        ));
    }
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>dui CPU effect groups</title>\
         <style>body{{font:14px system-ui;margin:24px}}td,th{{padding:8px;text-align:left;vertical-align:top}}\
         .stage{{position:relative;background:#fff;outline:1px solid #ddd}}img{{display:block;outline:1px solid #ddd;background:#fff}}</style>\
         <h1>CPU effect groups</h1><p>Left: this browser draws the CSS. Right: the dui CPU group raster at 2x.</p>\
         <table><tr><th>case</th><th>browser</th><th>dui</th></tr>{rows}</table>"
    );
    std::fs::write(dir.join("index.html"), page).expect("page");
}

fn raster(width: f32, height: f32) -> Raster {
    Raster::new(area(width, height), 1.0).expect("raster")
}

#[test]
fn overlapping_children_under_group_opacity_show_the_group() {
    // Two opaque squares overlap; the group is then drawn at half opacity.
    let mut group = raster(3.0, 1.0);
    let mut red = raster(2.0, 1.0);
    red.pixels.fill([1.0, 0.0, 0.0, 1.0]);
    let mut blue = raster(2.0, 1.0);
    blue.left = 1;
    blue.pixels.fill([0.0, 0.0, 1.0, 1.0]);
    over_into(&mut group, &red, 1.0);
    over_into(&mut group, &blue, 1.0);
    let mut page = raster(3.0, 1.0);
    page.pixels.fill([1.0, 1.0, 1.0, 1.0]);
    over_into(&mut page, &group, 0.5);
    // The overlap is half blue over white, with no red showing through.
    assert_eq!(page.pixels[1], [0.5, 0.5, 1.0, 1.0]);
    assert_eq!(page.pixels[0], [1.0, 0.5, 0.5, 1.0]);
}

#[test]
fn rings_leave_their_hole() {
    let mut out = raster(4.0, 4.0);
    let outer = Bounds {
        origin: point(px(0.0), px(0.0)),
        size: size(px(4.0), px(4.0)),
    };
    let inner = Bounds {
        origin: point(px(1.0), px(1.0)),
        size: size(px(2.0), px(2.0)),
    };
    fill_ring(
        &mut out,
        (outer, EllipticalRadii::default()),
        Some((inner, EllipticalRadii::default())),
        |pixel, share| *pixel = [share; 4],
    );
    let filled = out.pixels.iter().filter(|pixel| pixel[3] > 0.0).count();
    assert_eq!(filled, 12);
    assert_eq!(out.pixels[5][3], 0.0);
}

#[test]
fn images_sample_between_texels() {
    // Two texels, black and white, straight BGRA.
    let bytes = [0, 0, 0, 255, 255, 255, 255, 255];
    assert_eq!(sample_bgra(&bytes, 2, 1, 0.5, 0.5), [0.0, 0.0, 0.0, 1.0]);
    let middle = sample_bgra(&bytes, 2, 1, 1.0, 0.5);
    assert!((middle[0] - 0.5).abs() < 1.0e-6 && middle[3] == 1.0);
}

/// A material shows what is behind the box, and only that: the red beside it stays out.
#[test]
fn a_material_covers_the_blurred_colors_behind_the_box() {
    let shown = |word: &str| {
        let keyword = |value: &str| json!({"kind":"keyword","value":value});
        let style = json!({"surfaceMaterial": keyword("ultra-thin"),
            "materialActivity": keyword(word)});
        let grey = json!({"backgroundColor":{"kind":"color","value":"#333333"}});
        let specs = [
            ("g", None, [0.0, 0.0, 60.0, 20.0, 0.0], json!({})),
            ("a", Some("g"), [0.0, 0.0, 20.0, 20.0, 0.0], red()),
            ("b", Some("g"), [20.0, 0.0, 40.0, 20.0, 0.0], grey),
            ("m", Some("g"), [20.0, 0.0, 40.0, 20.0, 0.0], style),
        ];
        let out = draw_on(&specs, area(60.0, 20.0), 1.0, Some(0xffffffff));
        assert_eq!(at(&out, 10, 10), [1.0, 0.0, 0.0, 1.0]);
        at(&out, 22, 10).map(|part| (part * 255.0).round())
    };
    // 36 % of the grey 246 over 64 % of the grey 51.
    assert_eq!(shown("auto"), [121.0, 121.0, 121.0, 255.0]);
    assert_eq!(shown("inactive"), [240.0, 240.0, 240.0, 255.0]);
}

/// Glass 50 by 40 over an even grey, against a window of macOS 26.5 at two pixels a point.
#[test]
fn glass_looks_as_in_a_window_of_macos() {
    let keyword = |value: &str| json!({"kind":"keyword","value":value});
    let glass = json!({"surfaceMaterial": keyword("glass"),
        "borderRadius":{"kind":"length","value":10,"unit":"px"}});
    let grey = json!({"backgroundColor":{"kind":"color","value":"#a2a2a2"}});
    let specs = [
        ("g", None, [0.0, 0.0, 150.0, 140.0, 0.0], grey),
        ("m", Some("g"), [50.0, 50.0, 50.0, 40.0, 0.0], glass),
    ];
    let out = draw_on(&specs, area(150.0, 140.0), 2.0, Some(0xffffffff));
    let level = |x: i32, y: i32| (at(&out, x, y)[0] * 255.0).round();
    let near = |got: f32, wanted: f32, by: f32| {
        assert!((got - wanted).abs() <= by, "{got} is not {wanted}");
    };
    near(level(150, 140), 241.0, 1.0);
    // The light on the left edge, and the pixel beside it.
    near(level(100, 140), 252.0, 2.0);
    near(level(101, 140), 248.0, 2.0);
    // The shadow under the box, at its side and above it.
    near(level(150, 181), 155.0, 1.0);
    near(level(98, 140), 157.0, 1.0);
    near(level(150, 98), 159.0, 1.0);
}

/// Two surfaces of one union are the box around them; those of a container flow together.
#[test]
fn glass_surfaces_join() {
    let keyword = |value: &str| json!({"kind":"keyword","value":value});
    let between = |union: Value, distance: f64| {
        let glass = json!({"surfaceMaterial": keyword("glass-clear"), "materialUnion": union,
            "borderRadius":{"kind":"length","value":16,"unit":"px"}});
        let grey = json!({"backgroundColor":{"kind":"color","value":"#000000"},
            "materialUnionDistance":{"kind":"length","value":distance,"unit":"px"}});
        let specs = [
            ("g", None, [0.0, 0.0, 200.0, 80.0, 0.0], grey),
            ("a", Some("g"), [10.0, 10.0, 70.0, 60.0, 0.0], glass.clone()),
            ("b", Some("g"), [100.0, 10.0, 70.0, 60.0, 0.0], glass),
        ];
        let out = draw_on(&specs, area(200.0, 80.0), 1.0, Some(0xffffffff));
        [at(&out, 90, 40)[0] > 0.0, at(&out, 90, 11)[0] > 0.0]
    };
    assert_eq!(between(keyword("none"), 0.0), [false, false]);
    assert_eq!(between(keyword("none"), 30.0), [false, false]);
    assert_eq!(between(keyword("none"), 60.0), [true, false]);
    assert_eq!(between(keyword("\"bar\""), 0.0), [true, true]);
}
