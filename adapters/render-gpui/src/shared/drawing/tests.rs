use super::{
    Vector,
    ink::cone_apex,
    markup::{IDENTITY, Markup, NO_BOXES, TextBoxes},
    paths::arc_data,
    words::whole_pixel_baseline,
};
use dui_core::source_model as sm;
use dui_layout::drawing_text::TextBoxLayout;
use std::f64::consts::TAU;

fn drawing(commands: serde_json::Value) -> sm::Drawing {
    serde_json::from_value(serde_json::json!({
        "source": "canvas-2d", "width": 20.0, "height": 10.0, "commands": commands
    }))
    .expect("drawing")
}

fn markup(commands: serde_json::Value) -> (String, Vec<(String, String)>) {
    Markup::write(
        &drawing(commands),
        (&|font| (font.families.join(", "), None), None),
        Some(&NO_BOXES),
    )
}

#[test]
fn a_fill_keeps_its_transform_clip_and_paint() {
    let rect = serde_json::json!({"segments": [
        {"kind": "move", "x": 0.0, "y": 0.0}, {"kind": "line", "x": 10.0, "y": 0.0},
        {"kind": "line", "x": 10.0, "y": 5.0}, {"kind": "close"}]});
    let paint = serde_json::json!({"source": {"kind": "color", "color": "#ff000080"},
        "opacity": 0.5, "blend": "source-over"});
    let (svg, issues) = markup(serde_json::json!([
        {"op": "transform", "matrix": [2.0, 0.0, 0.0, 2.0, 1.0, 1.0]},
        {"op": "clip", "path": rect, "fillRule": "evenodd"},
        {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"}
    ]));
    assert!(issues.is_empty());
    assert!(svg.contains("<clipPath id=\"dui-draw-clip-1\""), "{svg}");
    assert!(svg.contains("clip-rule=\"evenodd\" transform=\"matrix(2 0 0 2 1 1)\""));
    assert!(svg.contains(
        "<g clip-path=\"url(#dui-draw-clip-1)\"><path d=\"M0 0L10 0L10 5Z\" fill-rule=\"nonzero\" \
         fill=\"#ff0000\" fill-opacity=\"0.25098039215686274\""
    ), "{svg}");
}

#[test]
fn an_arc_is_drawn_in_quarter_turns_from_a_line_to_its_start() {
    let mut data = String::new();
    arc_data(
        &mut data,
        &sm::DrawSegment::Arc {
            cx: 10.0,
            cy: 10.0,
            rx: 5.0,
            ry: 5.0,
            rotation: 0.0,
            start: 0.0,
            end: TAU,
            counterclockwise: false,
        },
        true,
    );
    assert!(data.starts_with("L15 10A5 5 0 0 1 "), "{data}");
    assert_eq!(data.matches('A').count(), 4);
}

/// The BGRA pixel at `x`, `y` of the drawing's markup drawn at its own size.
fn pixel(svg: &str, x: usize, y: usize) -> [u8; 4] {
    let pixels = Vector::read(svg.as_bytes())
        .and_then(|vector| vector.pixels(20, 10))
        .expect("pixels");
    let at = (y * 20 + x) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

#[test]
fn mask_operators_weigh_the_layer_and_the_shape_by_each_other() {
    let rect = |x0: f64, x1: f64| {
        serde_json::json!({"segments": [
            {"kind": "move", "x": x0, "y": 0.0}, {"kind": "line", "x": x1, "y": 0.0},
            {"kind": "line", "x": x1, "y": 10.0}, {"kind": "line", "x": x0, "y": 10.0},
            {"kind": "close"}]})
    };
    let paint = |color: &str, blend: &str| {
        serde_json::json!({"source": {"kind": "color", "color": color},
            "opacity": 1.0, "blend": blend})
    };
    let fill = |path, paint| {
        serde_json::json!({"op": "fill", "path": path, "paint": paint,
        "fillRule": "nonzero"})
    };
    // Red on the left half, then blue over everything with `source-in`: blue where
    // red was, nothing elsewhere.
    let (svg, issues) = markup(serde_json::json!([
        fill(rect(0.0, 10.0), paint("#ff0000ff", "source-over")),
        fill(rect(0.0, 20.0), paint("#0000ffff", "source-in"))
    ]));
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(pixel(&svg, 5, 5), [255, 0, 0, 255]);
    assert_eq!(pixel(&svg, 15, 5)[3], 0);
    // `destination-out` inside a clip of the right quarter erases only there.
    let (svg, issues) = markup(serde_json::json!([
        fill(rect(0.0, 20.0), paint("#ff0000ff", "source-over")),
        {"op": "clip", "path": rect(15.0, 20.0), "fillRule": "nonzero"},
        fill(rect(10.0, 20.0), paint("#000000ff", "destination-out"))
    ]));
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(pixel(&svg, 12, 5), [0, 0, 255, 255]);
    assert_eq!(pixel(&svg, 17, 5)[3], 0);
    // `destination-over` draws under what is there.
    let (svg, _) = markup(serde_json::json!([
        fill(rect(0.0, 10.0), paint("#ff0000ff", "source-over")),
        fill(rect(0.0, 20.0), paint("#00ff00ff", "destination-over"))
    ]));
    assert_eq!(pixel(&svg, 5, 5), [0, 0, 255, 255]);
    assert_eq!(pixel(&svg, 15, 5), [0, 255, 0, 255]);
}

#[test]
fn a_text_box_draws_the_lines_layout_gave_it_inside_its_clip() {
    let command = serde_json::json!({"op": "textBox", "text": "one two", "x": 2.0,
        "y": 1.0, "width": 16.0, "height": 8.0, "anchor": [0.0, 0.0], "align": "left",
        "rightToLeft": false,
        "font": {"families": ["serif"], "size": 4.0, "weight": 400.0, "italic": false},
        "paint": {"source": {"kind": "color", "color": "#000000ff"}, "opacity": 1.0,
                  "blend": "source-over"}});
    let line = |text: &str, baseline| dui_layout::drawing_text::TextBoxLine {
        text: text.to_owned(),
        x: 2.0,
        baseline,
        width: 12.0,
    };
    let boxes = TextBoxes::from([(
        0,
        Ok(TextBoxLayout {
            lines: vec![line("one", 4.0), line("two", 8.0)],
            clip: Some([2.0, 1.0, 16.0, 8.0]),
        }),
    )]);
    let commands = serde_json::json!([command]);
    let fonts = |font: &sm::DrawFont| (font.families.join(", "), None);
    let (svg, issues) = Markup::write(&drawing(commands.clone()), (&fonts, None), Some(&boxes));
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(svg.matches("<text").count(), 2, "{svg}");
    assert!(svg.contains("M2 1L18 1L18 9L2 9Z"), "{svg}");
    assert!(
        svg.contains(">one</text>") && svg.contains(">two</text>"),
        "{svg}"
    );
    // Without its layout the box is named, not drawn.
    let (svg, issues) = Markup::write(&drawing(commands), (&fonts, None), Some(&NO_BOXES));
    assert!(!svg.contains("<text"));
    assert_eq!(issues[0].0, "textBox");
}

#[test]
fn canvas_text_sits_on_a_whole_pixel_when_it_is_upright() {
    assert_eq!(whole_pixel_baseline(IDENTITY, 20.25), 20.0);
    assert_eq!(whole_pixel_baseline(IDENTITY, 20.5), 21.0);
    assert_eq!(
        whole_pixel_baseline([2.0, 0.0, 0.0, 2.0, 0.0, 1.0], 10.1),
        10.0
    );
    assert_eq!(
        whole_pixel_baseline([0.0, 1.0, -1.0, 0.0, 0.0, 0.0], 3.3),
        3.3
    );
}

#[test]
fn what_cannot_be_drawn_is_named() {
    let paint = serde_json::json!({"source": {"kind": "color", "color": "#000000ff"},
        "opacity": 1.0, "blend": "destination-atop"});
    let clip = serde_json::json!({"segments": [{"kind": "move", "x": 0.0, "y": 0.0},
        {"kind": "line", "x": 20.0, "y": 10.0}]});
    let (svg, issues) = markup(serde_json::json!([
        {"op": "clip", "path": clip, "fillRule": "nonzero"},
        {"op": "fill", "path": {"segments": []}, "paint": paint, "fillRule": "nonzero"},
        {"op": "unsupported", "name": "filter", "reason": "a filter is not modeled"}
    ]));
    assert!(!svg.contains("fill-opacity"));
    let names: Vec<&str> = issues.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["destination-atop", "filter"]);
}

#[test]
fn a_clear_masks_what_was_drawn_before() {
    let paint = serde_json::json!({"source": {"kind": "color", "color": "#000000ff"},
        "opacity": 1.0, "blend": "source-over"});
    let rect = serde_json::json!({"segments": [{"kind": "move", "x": 0.0, "y": 0.0},
        {"kind": "line", "x": 20.0, "y": 10.0}]});
    let (svg, _) = markup(serde_json::json!([
        {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"},
        {"op": "clear", "x": 1.0, "y": 1.0, "width": 2.0, "height": 2.0},
        {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"},
        {"op": "clear", "x": 0.0, "y": 0.0, "width": 20.0, "height": 10.0}
    ]));
    assert!(
        !svg.contains("<path d"),
        "a full clear removes everything: {svg}"
    );
    let (svg, _) = markup(serde_json::json!([
        {"op": "fill", "path": rect, "paint": paint, "fillRule": "nonzero"},
        {"op": "clear", "x": 1.0, "y": 1.0, "width": 2.0, "height": 2.0}
    ]));
    assert!(
        svg.contains("<g mask=\"url(#dui-draw-clear-1)\"><path"),
        "{svg}"
    );
}

#[test]
fn canvas_baselines_sit_on_the_em_box() {
    // Chrome, 24px Arial (OS/2 typo ascent 1491, descent 431): `top` is 18.625px above
    // the alphabetic baseline, `bottom` 5.375px below it and `middle` 6.625px above.
    let below = 431.0 / (1491.0 + 431.0);
    let fonts = move |_: &sm::DrawFont| ("Arial".to_owned(), Some(below));
    let text = |baseline: &str| {
        serde_json::json!({"op": "text", "text": "A", "x": 0.0, "y": 50.0,
            "font": {"families": ["Arial"], "size": 24.0, "weight": 400.0, "italic": false},
            "align": "start", "baseline": baseline, "rightToLeft": false,
            "paint": {"source": {"kind": "color", "color": "#000000ff"},
                      "opacity": 1.0, "blend": "source-over"}})
    };
    // A canvas then draws the baseline on a whole pixel.
    for (baseline, y) in [("top", 69.0), ("bottom", 45.0), ("middle", 57.0)] {
        let (svg, _) = Markup::write(
            &drawing(serde_json::json!([text(baseline)])),
            (&fonts, None),
            None,
        );
        let at = svg
            .split("y=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .and_then(|y| y.parse::<f64>().ok())
            .expect("y");
        assert!((at - y).abs() < 0.01, "{baseline}: {at}");
        assert!(svg.contains("dominant-baseline=\"alphabetic\""));
    }
}

#[test]
fn a_start_radius_moves_the_stops_along_the_cone() {
    let stops = [
        sm::DrawStop {
            offset: 0.0,
            color: "#ffffffff".into(),
        },
        sm::DrawStop {
            offset: 1.0,
            color: "#000000ff".into(),
        },
    ];
    let (moved, open) = cone_apex([10.0, 10.0, 10.0], [10.0, 10.0, 50.0], &stops).expect("apex");
    // The start circle of radius 10 lies a fifth of the way to the end circle.
    assert_eq!(
        moved.iter().map(|stop| stop.offset).collect::<Vec<_>>(),
        [0.0, 0.2, 1.0]
    );
    assert!(open.contains("fx=\"10\" fy=\"10\""), "{open}");
    assert!(cone_apex([0.0, 0.0, 5.0], [100.0, 0.0, 10.0], &stops).is_none());
}
