use super::*;
use crate::{RenderEnv, page_fonts::PageFonts, serialized_inline_svg_in_box, svg_options};
use serde_json::{Value, json};

#[test]
fn a_generic_family_the_machine_lacks_is_drawn_in_the_bundled_font() {
    let mut fonts = Database::new();
    fonts.load_font_data(damascene_fonts_roboto::ROBOTO_REGULAR.to_vec());
    assert_eq!(held_family(&fonts, "serif"), "Roboto");
    assert!(fonts.faces().any(|face| face.families[0].0 == "Roboto"));
}

/// The faces of a page family with two weights, an italic and a second face for digits.
fn page() -> (Value, RenderEnv, PageFonts) {
    let face = |file: &str, weight: &str, style: &str, range: &str| {
        json!({"family": "Page", "weight": weight, "style": style, "unicodeRange": range,
            "screenEvidence": {"status": "applies", "media": ""},
            "sources": [{"kind": "asset", "asset": file, "path": file}]})
    };
    let letters = "U+20-2F, U+3A-7E";
    let model = json!({
        "documentStyle": {"fontFaces": [
            face("DuiTestSans-Regular.ttf", "400", "normal", letters),
            face("DuiTestSans-Bold.ttf", "700", "normal", letters),
            face("DuiTestSans-Italic.ttf", "400", "italic", letters),
            face("DuiTestDigits.ttf", "400", "normal", "U+30-39"),
        ]},
        "root": {"style": [{"property": "fontFamily", "value": {"kind": "keyword", "value": "Page, serif"}}]},
    });
    let env = RenderEnv {
        asset_dir: Some(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/page-fonts/fonts").into()),
        ..RenderEnv::default()
    };
    let fonts = PageFonts::load(&model, &env);
    let model = fonts.page_model(&model).into_owned();
    (model, env, fonts)
}

/// The width of each text of `drawing`, which stands in a page whose text is 20 pixels in the
/// family of [`page`], and the faces of its letters by name, weight and slope.
fn drawn(drawing: &Value) -> Vec<(f32, Vec<(u16, Style, char)>)> {
    text_shadow::install_for_test();
    let (model, env, _fonts) = page();
    let family = model["root"]["style"][0]["value"]["value"]
        .as_str()
        .expect("the family of the page");
    let inherited = vec![
        ("font-family", shared::svg_font_family(family)),
        ("font-size", "20".to_owned()),
    ];
    let svg = serialized_inline_svg_in_box(drawing, None, &env, (None, inherited)).expect("svg");
    let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("tree");
    let mut out = Vec::new();
    collect(tree.root(), &tree, &mut out);
    out
}

fn collect(group: &usvg::Group, tree: &usvg::Tree, out: &mut Vec<(f32, Vec<(u16, Style, char)>)>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => collect(group, tree, out),
            usvg::Node::Text(text) => {
                let glyphs = text
                    .layouted()
                    .iter()
                    .flat_map(|span| &span.positioned_glyphs);
                let faces = glyphs.filter_map(|glyph| {
                    let face = tree.fontdb().face(glyph.font)?;
                    let known = face.families[0].0.starts_with("dui-page-font-");
                    let digits = !has(tree.fontdb(), glyph.font, 'A');
                    let kind = match (known, digits) {
                        (false, _) => 'i',
                        (true, true) => 'd',
                        (true, false) => 'l',
                    };
                    Some((face.weight.0, face.style, kind))
                });
                out.push((text.bounding_box().width(), faces.collect()));
            }
            usvg::Node::Path(_) | usvg::Node::Image(_) => {}
        }
    }
}

fn text(props: Value, content: &str) -> Value {
    json!({"kind": "element", "id": content, "tag": "text", "props": props, "style": [],
        "location": {}, "children": [{"kind": "text", "id": "t", "location": {},
            "parts": [{"kind": "literal", "value": content}]}]})
}

fn drawing(texts: Vec<Value>) -> Value {
    json!({"kind": "element", "id": "s", "tag": "svg", "props": {}, "style": [],
        "location": {}, "children": texts})
}

#[cfg(target_os = "macos")]
#[test]
fn text_of_a_drawing_takes_the_family_weight_slope_and_spacing_of_the_page() {
    let prop = |name: &str, value: &str| json!({name: {"kind": "literal", "value": value}});
    let found = drawn(&drawing(vec![
        text(json!({}), "AAAA"),
        text(prop("fontWeight", "700"), "AAAA"),
        text(prop("fontStyle", "italic"), "AAAA"),
        text(prop("letterSpacing", "3"), "AAAA"),
        text(prop("fontSize", "40"), "AAAA"),
    ]));
    let (widths, faces): (Vec<_>, Vec<_>) = found.into_iter().unzip();
    assert_eq!(faces[0], vec![(400, Style::Normal, 'l'); 4]);
    assert_eq!(faces[1], vec![(700, Style::Normal, 'l'); 4]);
    assert_eq!(faces[2], vec![(400, Style::Italic, 'l'); 4]);
    // An A of the test font is 0.485 em wide.
    assert!((widths[0] - 4.0 * 0.485 * 20.0).abs() < 0.1, "{widths:?}");
    assert!(
        (widths[3] - widths[0] - 4.0 * 3.0).abs() < 3.1,
        "{widths:?}"
    );
    assert!((widths[4] - 2.0 * widths[0]).abs() < 0.1, "{widths:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn each_character_takes_the_face_whose_range_has_it() {
    let found = drawn(&drawing(vec![
        text(json!({}), "A1A"),
        text(json!({}), "12"),
    ]));
    let kinds = |at: usize| {
        found[at]
            .1
            .iter()
            .map(|(.., kind)| *kind)
            .collect::<String>()
    };
    assert_eq!(kinds(0), "ldl");
    assert_eq!(kinds(1), "dd");
}

#[test]
fn text_without_a_page_family_is_drawn_in_an_installed_font() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='90' height='30'>\
        <text y='20' font-family='Roboto'>A</text></svg>";
    let tree = usvg::Tree::from_str(svg, &svg_options(svg)).expect("tree");
    let mut out = Vec::new();
    collect(tree.root(), &tree, &mut out);
    assert_eq!(out[0].1[0].2, 'i');
}
