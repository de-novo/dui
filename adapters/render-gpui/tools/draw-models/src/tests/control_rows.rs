//! Compare ink from the two control paint paths to an ordinary line laid out at CSS size.

use super::*;

fn label(tag: &str, height: Option<f64>, css_zoom: f64) -> Value {
    let mut style = json!({
        "display": {"kind": "keyword", "value": "block"},
        "width": length(120.0), "height": length(height.unwrap_or(26.0)),
        "overflowX": {"kind": "keyword", "value": "hidden"},
        "overflowY": {"kind": "keyword", "value": "hidden"},
        "appearance": {"kind": "keyword", "value": "none"},
        "background": colour("#ffffff"), "color": colour("#cc1133"),
        "fontFamily": {"kind": "keyword", "value": "Arial, sans-serif"},
        "fontSize": length(15.0),
    });
    if let Some(px) = height {
        style["lineHeight"] = length(px);
    }
    if css_zoom != 1.0 {
        style["zoom"] = json!({"kind": "number", "value": css_zoom});
    }
    for side in ["Top", "Bottom", "Start", "End"] {
        style[format!("padding{side}")] = length(0.0);
    }
    for side in ["Top", "Bottom", "Left", "Right"] {
        style[format!("border{side}Width")] = length(0.0);
    }
    let text = json!({"kind": "literal", "value": "Hg"});
    let mut field = element("label", &style, vec![]);
    field["tag"] = json!(tag);
    if tag == "span" {
        field["children"] = json!([{
            "kind": "text", "id": "text", "location": from(), "parts": [text]
        }]);
    } else {
        field["props"] = json!({"data-dui-control-value": text});
    }
    page(vec![field])
}

fn ink(
    screen: &mut Screen,
    model: &Value,
    place: Camera,
    on_map: bool,
    device: usize,
) -> Vec<usize> {
    let pixels = screen.picture_at(model, None, (place, on_map));
    assert_eq!(pixels.len(), 400 * 300 * 4 * device * device);
    // Only the label is red. Backgrounds, clips and the card surround cannot count as text.
    let glyphs: Vec<_> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(index, p)| (p[0].saturating_sub(p[1]) > 64 && p[3] > 128).then_some(index))
        .collect();
    assert!(!glyphs.is_empty(), "label must contain ink");
    glyphs
}

#[test]
fn web_controls_keep_the_baseline_of_the_unscaled_line() {
    let mut screen = Screen::new();
    for device in [1, 2] {
        screen
            .cx
            .simulate_window_scale_factor_change(screen.window.into(), device as f32);
        for (tag, height, css_zoom) in [
            ("textarea", Some(18.999), 1.0),
            ("input", Some(16.0), 1.0),
            ("textarea", None, 1.0),
            ("textarea", Some(18.999), 0.8),
            ("input", Some(16.0), 1.25),
        ] {
            let reference = label("span", height, css_zoom);
            let field = label(tag, height, css_zoom);
            for zoom in [1.0, 0.5, 0.8, 1.25, 1.5] {
                let place = Camera { away: 8.0, zoom };
                let want = ink(&mut screen, &reference, place, false, device);
                for on_map in [false, true] {
                    let actual = ink(&mut screen, &field, place, on_map, device);
                    assert!(
                        actual == want,
                        "{tag} {height:?}, CSS zoom {css_zoom} at {zoom}×, device={device}, map={on_map}, glyph pixels {} vs {}, first {:?} vs {:?}",
                        actual.len(),
                        want.len(),
                        actual.first(),
                        want.first()
                    );
                }
            }
        }
    }
}
