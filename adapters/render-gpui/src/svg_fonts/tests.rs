use super::*;
use crate::svg_options;

/// These read the faces of a page, which needs the text system of the Mac.
#[cfg(target_os = "macos")]
mod page_family;

#[test]
fn a_generic_family_the_machine_lacks_is_drawn_in_the_bundled_font() {
    let mut fonts = Database::new();
    fonts.load_font_data(damascene_fonts_roboto::ROBOTO_REGULAR.to_vec());
    assert_eq!(held_family(&fonts, "serif"), "Roboto");
    assert!(fonts.faces().any(|face| face.families[0].0 == "Roboto"));
}

/// The width of a text and the faces of its letters: weight, slope, and whether it is a face of
/// the page.
type Shown = (f32, Vec<(u16, Style, bool)>);

fn collect(group: &usvg::Group, tree: &usvg::Tree, out: &mut Vec<Shown>) {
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
                    Some((face.weight.0, face.style, known))
                });
                out.push((text.bounding_box().width(), faces.collect()));
            }
            usvg::Node::Path(_) | usvg::Node::Image(_) => {}
        }
    }
}

#[test]
fn text_without_a_page_family_is_drawn_in_an_installed_font() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='90' height='30'>\
        <text y='20' font-family='Roboto'>A</text></svg>";
    let tree = usvg::Tree::from_str(svg, &svg_options(svg)).expect("tree");
    let mut out = Vec::new();
    collect(tree.root(), &tree, &mut out);
    assert!(!out[0].1[0].2);
}
