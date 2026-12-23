//! A drawing written again with every style on its element.
//!
//! Nothing in the result selects by name or place, so its text can be wrapped and replaced.
//! `usvg` 0.49 writes the gradient or pattern of a text that is sized by the text's box under a
//! name it does not define: the text and its laid out spans hold two copies with a name each,
//! and only the second is written out. So those names are put right here.

use std::{collections::HashSet, ops::Range};
use usvg::roxmltree;

/// The drawing `tree` as text, or `None` when it would not be the same drawing.
pub(crate) fn written(tree: &usvg::Tree) -> Option<String> {
    let options = usvg::WriteOptions {
        preserve_text: true,
        indent: usvg::Indent::None,
        ..usvg::WriteOptions::default()
    };
    let svg = tree.to_string(&options);
    if !svg.contains("url(#") {
        return Some(svg);
    }
    let svg = renamed(svg, tree)?;
    every_name_is_known(&svg).then_some(svg)
}

/// The places of the texts of a written drawing, in the order of [`texts`].
pub(crate) fn elements(document: &roxmltree::Document) -> Vec<Range<usize>> {
    let named = |node: &roxmltree::Node, name: &str| node.tag_name().name() == name;
    document
        .descendants()
        .filter(|node| named(node, "text"))
        .filter(|node| !node.ancestors().any(|node| named(&node, "defs")))
        .map(|node| node.range())
        .collect()
}

/// The texts of a drawing, without those of its patterns, masks and clips.
pub(crate) fn texts(tree: &usvg::Tree) -> Vec<&usvg::Text> {
    fn walk<'t>(group: &'t usvg::Group, found: &mut Vec<&'t usvg::Text>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(group) => walk(group, found),
                usvg::Node::Text(text) => found.push(text),
                usvg::Node::Path(_) | usvg::Node::Image(_) => {}
            }
        }
    }
    let mut found = Vec::new();
    walk(tree.root(), &mut found);
    found
}

fn renamed(svg: String, tree: &usvg::Tree) -> Option<String> {
    let texts = texts(tree);
    let changes: Vec<_> = texts
        .iter()
        .map(|text| names(text))
        .collect::<Option<_>>()?;
    if changes.iter().all(Vec::is_empty) {
        return Some(svg);
    }
    let document = roxmltree::Document::parse(&svg).ok()?;
    let elements = elements(&document);
    if elements.len() != texts.len() {
        return None;
    }
    let (mut out, mut from) = (String::new(), 0);
    for (range, changes) in elements.into_iter().zip(changes) {
        out.push_str(&svg[from..range.start]);
        out.push_str(&with_names(&svg[range.clone()], &changes));
        from = range.end;
    }
    out.push_str(&svg[from..]);
    Some(out)
}

/// The names the paints of a text are written under, each with the one it is defined under.
/// `None` when they cannot be told.
fn names(text: &usvg::Text) -> Option<Vec<(&str, &str)>> {
    let spans = text.chunks().iter().flat_map(usvg::TextChunk::spans);
    let written: Vec<_> = spans
        .flat_map(|span| paints(span.fill(), span.stroke()))
        .collect();
    let defined: Vec<_> = text
        .layouted()
        .iter()
        .flat_map(|span| paints(span.fill.as_ref(), span.stroke.as_ref()))
        .collect();
    if written.iter().all(|name| defined.contains(name)) {
        return Some(Vec::new());
    }
    (written.len() == defined.len()).then(|| written.into_iter().zip(defined).collect())
}

fn paints<'a>(
    fill: Option<&'a usvg::Fill>,
    stroke: Option<&'a usvg::Stroke>,
) -> impl Iterator<Item = &'a str> {
    let paints = [fill.map(usvg::Fill::paint), stroke.map(usvg::Stroke::paint)];
    paints
        .into_iter()
        .flatten()
        .filter_map(|paint| match paint {
            usvg::Paint::Color(_) => None,
            usvg::Paint::LinearGradient(gradient) => Some(gradient.id()),
            usvg::Paint::RadialGradient(gradient) => Some(gradient.id()),
            usvg::Paint::Pattern(pattern) => Some(pattern.id()),
        })
}

/// The names in `url(#…)` of a source, each with the text up to it.
fn used(svg: &str) -> impl Iterator<Item = (&str, &str)> {
    svg.split("url(#")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
}

fn with_names(svg: &str, changes: &[(&str, &str)]) -> String {
    let start = svg.find("url(#").unwrap_or(svg.len());
    let mut out = svg[..start].to_owned();
    for (name, rest) in used(svg) {
        let change = changes.iter().find(|(written, _)| *written == name);
        out.push_str("url(#");
        out.push_str(change.map_or(name, |(_, defined)| defined));
        out.push(')');
        out.push_str(rest);
    }
    out
}

fn every_name_is_known(svg: &str) -> bool {
    let Ok(document) = roxmltree::Document::parse(svg) else {
        return false;
    };
    let known: HashSet<_> = document
        .descendants()
        .filter_map(|node| node.attribute("id"))
        .collect();
    document
        .descendants()
        .flat_map(|node| node.attributes())
        .flat_map(|attribute| used(attribute.value()))
        .all(|(name, _)| known.contains(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector_image::Vector;

    const PAINTS: &str = "<linearGradient id='g'><stop stop-color='red'/>\
        <stop offset='1' stop-color='#fe0000'/></linearGradient>\
        <radialGradient id='r'><stop stop-color='lime'/>\
        <stop offset='1' stop-color='#00fe00'/></radialGradient>\
        <pattern id='p' width='1' height='1'><rect width='99' height='99' fill='blue'/></pattern>";

    /// The ink of a drawing in blue, green and red, in whole pixels.
    fn inks(content: &str) -> [f32; 3] {
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100' \
             font-family='Roboto' font-size='24'>{PAINTS}{content}</svg>"
        );
        let vector = Vector::read(svg.as_bytes()).expect("svg");
        let pixels = vector.pixels(100, 100).expect("pixels");
        let mut inks = [0.0; 3];
        for pixel in pixels.as_chunks::<4>().0 {
            for (ink, value) in inks.iter_mut().zip(pixel) {
                *ink += f32::from(*value) * f32::from(pixel[3]) / 255.0 / 255.0;
            }
        }
        inks
    }

    #[test]
    fn text_keeps_a_paint_sized_by_its_box() {
        for (paint, channel) in [("p", 0), ("r", 1), ("g", 2)] {
            let ink = inks(&format!(
                "<text x='20' y='50' fill='url(#{paint})'>H</text>"
            ));
            assert!(ink[channel] > 50.0, "{paint}: {ink:?}");
        }
    }

    #[test]
    fn every_text_keeps_its_own_paint() {
        let ink = inks(
            "<rect width='10' height='10' fill='url(#g)'/>\
             <text x='20' y='30' fill='url(#g)'>H<tspan fill='url(#r)'>H</tspan></text>\
             <text x='20' y='70' fill='url(#p)'>H</text>",
        );
        assert!(ink.iter().all(|ink| *ink > 50.0), "{ink:?}");
        assert!(ink[2] > 150.0, "{ink:?}");
    }

    #[test]
    fn a_name_that_is_not_defined_is_noticed() {
        let svg = |name: &str| format!("<svg><g id='a'/><text fill='url(#{name})'/></svg>");
        assert!(every_name_is_known(&svg("a")));
        assert!(!every_name_is_known(&svg("b")));
        assert_eq!(
            with_names("<a fill='url(#b)' stroke='url(#c)'/>", &[("b", "d")]),
            "<a fill='url(#d)' stroke='url(#c)'/>"
        );
    }
}
