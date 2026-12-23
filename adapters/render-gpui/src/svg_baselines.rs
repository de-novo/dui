//! Where Chrome puts the baselines of SVG text (measured in Chrome 161 at 1x and 2x).
//!
//! The baselines of a font come from its ascent and descent rounded to whole pixels at the
//! size on screen: `central` is the middle of the two, `hanging` 0.8 and `mathematical` half
//! of the ascent, `sub` and `super` half of the height. The glyphs then stand on a whole
//! pixel of the screen, unless the text is turned by less than a quarter.
//!
//! `usvg` uses the exact metrics and any place, and a parsed drawing cannot be changed. So a
//! drawing is read once with a number on every piece of its text, and read again for each
//! scale with the distance that moves each piece to its pixel.

use resvg::tiny_skia::Transform;
use ttf_parser::Face;
use usvg::{AlignmentBaseline, BaselineShift, DominantBaseline, roxmltree};

/// A drawing whose pieces of text can be moved.
pub(crate) struct Baselines {
    /// The source, cut at the start and at the end of every piece of text.
    parts: Vec<String>,
    /// The name of the element to wrap a piece in, with the prefix of its text element.
    names: Vec<String>,
    /// The drawing with the number of each piece as its innermost baseline shift.
    numbered: usvg::Tree,
}

/// The metrics of a font in em.
struct Metrics {
    ascent: f32,
    descent: f32,
    x_height: f32,
    subscript: f32,
    superscript: f32,
}

impl Metrics {
    fn of(font: &usvg::Font, options: &usvg::Options<'_>) -> Option<Self> {
        let mut fonts = options.fontdb.clone();
        let id = (options.font_resolver.select_font)(font, &mut fonts)?;
        fonts.with_face_data(id, |data, index| {
            let face = Face::parse(data, index).ok()?;
            let em = f32::from(face.units_per_em());
            let (ascent, descent) = (f32::from(face.ascender()), -f32::from(face.descender()));
            let x_height = face
                .x_height()
                .filter(|height| *height > 0)
                .map_or((ascent + descent) * 0.45, f32::from);
            // The offsets `usvg` moves by, to take them back.
            let offset = |own: Option<ttf_parser::ScriptMetrics>, other: f32| {
                own.map_or(other, |metrics| f32::from(metrics.y_offset) / em)
            };
            Some(Self {
                ascent: ascent / em,
                descent: descent / em,
                x_height: x_height / em,
                subscript: offset(face.subscript_metrics(), 5.0),
                superscript: offset(face.superscript_metrics(), 2.5),
            })
        })?
    }

    /// How far below its alphabetic baseline the text stands to put `baseline` there, with
    /// `size` pixels of the screen in an em.
    fn below(&self, baseline: AlignmentBaseline, size: f32) -> f32 {
        let (ascent, descent) = self.rounded(size);
        match baseline {
            AlignmentBaseline::Auto
            | AlignmentBaseline::Baseline
            | AlignmentBaseline::Alphabetic => 0.0,
            AlignmentBaseline::BeforeEdge | AlignmentBaseline::TextBeforeEdge => ascent,
            AlignmentBaseline::Middle => self.x_height * size / 2.0,
            AlignmentBaseline::Central => (ascent - descent) / 2.0,
            AlignmentBaseline::AfterEdge
            | AlignmentBaseline::TextAfterEdge
            | AlignmentBaseline::Ideographic => -descent,
            AlignmentBaseline::Hanging => ascent * 0.8,
            AlignmentBaseline::Mathematical => ascent / 2.0,
        }
    }

    fn rounded(&self, size: f32) -> (f32, f32) {
        ((self.ascent * size).round(), (self.descent * size).round())
    }
}

/// The baseline a piece of text is aligned by.
fn alignment(span: &usvg::TextSpan) -> AlignmentBaseline {
    match span.alignment_baseline() {
        AlignmentBaseline::Auto | AlignmentBaseline::Baseline => match span.dominant_baseline() {
            DominantBaseline::Auto
            | DominantBaseline::UseScript
            | DominantBaseline::NoChange
            | DominantBaseline::ResetSize
            | DominantBaseline::Alphabetic => AlignmentBaseline::Alphabetic,
            DominantBaseline::Ideographic => AlignmentBaseline::Ideographic,
            DominantBaseline::Hanging => AlignmentBaseline::Hanging,
            DominantBaseline::Mathematical => AlignmentBaseline::Mathematical,
            DominantBaseline::Central => AlignmentBaseline::Central,
            DominantBaseline::Middle => AlignmentBaseline::Middle,
            DominantBaseline::TextAfterEdge => AlignmentBaseline::TextAfterEdge,
            DominantBaseline::TextBeforeEdge => AlignmentBaseline::TextBeforeEdge,
        },
        own @ (AlignmentBaseline::BeforeEdge
        | AlignmentBaseline::TextBeforeEdge
        | AlignmentBaseline::Middle
        | AlignmentBaseline::Central
        | AlignmentBaseline::AfterEdge
        | AlignmentBaseline::TextAfterEdge
        | AlignmentBaseline::Ideographic
        | AlignmentBaseline::Alphabetic
        | AlignmentBaseline::Hanging
        | AlignmentBaseline::Mathematical) => own,
    }
}

/// The place of a baseline on the axis of the screen it stands across, as offset and scale.
/// `None` for text that is turned by less than a quarter.
fn across(place: Transform) -> Option<(f32, f32)> {
    if place.kx == 0.0 && place.ky == 0.0 {
        return Some((place.ty, place.sy));
    }
    (place.sx == 0.0 && place.sy == 0.0).then_some((place.tx, place.kx))
}

/// How far up a piece of text at `y` moves, in its own units, from where `usvg` puts it on
/// its alphabetic baseline.
fn raise(span: &usvg::TextSpan, metrics: &Metrics, y: f32, place: Transform) -> f32 {
    let scale =
        ((place.sx.powi(2) + place.ky.powi(2) + place.kx.powi(2) + place.sy.powi(2)) / 2.0).sqrt();
    let em = span.font_size().get();
    let (ascent, descent) = metrics.rounded(em * scale);
    let half = (ascent + descent) / 2.0 / scale;
    // The first shift is the number of the piece.
    let (mut wanted, mut given) = (-metrics.below(alignment(span), em * scale) / scale, 0.0);
    for shift in &span.baseline_shift()[1..] {
        let (ours, theirs) = match shift {
            BaselineShift::Baseline => (0.0, 0.0),
            BaselineShift::Subscript => (-half, -metrics.subscript * em),
            BaselineShift::Superscript => (half, metrics.superscript * em),
            BaselineShift::Number(up) => (*up, *up),
        };
        wanted += ours;
        given += theirs;
    }
    let Some((offset, step)) = across(place).filter(|(_, step)| *step != 0.0) else {
        return wanted - given;
    };
    // Float noise must not decide a place that stands halfway between two pixels.
    let pixel = (offset + step * (y - wanted) + 0.5 + 1e-3).floor();
    y - (pixel - offset) / step - given
}

/// Whether a rule of a style sheet can hold for an element because of its place or its name
/// among text, so that wrapping text would change what the sheet selects.
fn may_select_spans(sheet: &str) -> bool {
    let selectors = sheet
        .split('}')
        .filter_map(|rule| rule.split('{').next())
        .collect::<String>();
    ["*", ":", ">", "+", "~", "tspan"]
        .iter()
        .any(|part| selectors.contains(part))
}

impl Baselines {
    /// `None` for a drawing without text, or one whose text cannot be told apart.
    pub(crate) fn read(svg: &str, document: &roxmltree::Document<'_>) -> Option<Self> {
        let styled = document
            .descendants()
            .filter(|node| node.tag_name().name() == "style")
            .filter_map(|node| node.text())
            .any(may_select_spans);
        if styled || svg.contains("<!DOCTYPE") {
            return None;
        }
        let (mut parts, mut names, mut from) = (Vec::new(), Vec::new(), 0);
        for node in document.descendants().filter(roxmltree::Node::is_text) {
            let element = |name: &str| {
                let mut around = node.ancestors();
                around.find(|node| node.is_element() && node.tag_name().name() == name)
            };
            let Some(text) = element("text").filter(|_| element("textPath").is_none()) else {
                continue;
            };
            let range = node.range();
            let whole = svg[..range.start].ends_with('>') && svg[range.end..].starts_with('<');
            if !whole || range.start < from {
                return None;
            }
            let name = svg[text.range().start..].trim_start_matches('<');
            let prefix = name.split_once("text").map_or("", |(prefix, _)| prefix);
            names.push(format!("{prefix}tspan"));
            parts.push(svg[from..range.start].to_owned());
            parts.push(svg[range.clone()].to_owned());
            from = range.end;
        }
        if names.is_empty() {
            return None;
        }
        parts.push(svg[from..].to_owned());
        let numbered = wrapped(&parts, &names, |index| {
            format!("baseline-shift=\"{}\"", index + 1)
        });
        let numbered = usvg::Tree::from_str(&numbered, &crate::svg_options(&numbered)).ok()?;
        Some(Self {
            parts,
            names,
            numbered,
        })
    }

    /// The drawing with its text where it stands on a screen that shows it at `place`.
    pub(crate) fn tree(&self, place: Transform) -> Option<usvg::Tree> {
        let mut raises = vec![None; self.names.len()];
        let options = crate::svg_options("<text");
        measure(self.numbered.root(), place, &options, &mut raises);
        let svg = wrapped(&self.parts, &self.names, |index| {
            raises[index].map_or_else(String::new, |up: f32| {
                format!("alignment-baseline=\"alphabetic\" baseline-shift=\"{up}\"")
            })
        });
        usvg::Tree::from_str(&svg, &options).ok()
    }
}

/// The source with every piece of text in an element that has the attributes given for it.
fn wrapped(parts: &[String], names: &[String], attributes: impl Fn(usize) -> String) -> String {
    let mut out = String::new();
    for (index, part) in parts.iter().enumerate() {
        match names.get(index / 2).filter(|_| index % 2 == 1) {
            Some(name) => {
                let attributes = attributes(index / 2);
                out.push_str(&format!("<{name} {attributes}>{part}</{name}>"));
            }
            None => out.push_str(part),
        }
    }
    out
}

fn measure(
    group: &usvg::Group,
    place: Transform,
    options: &usvg::Options<'_>,
    raises: &mut [Option<f32>],
) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => measure(group, place, options, raises),
            usvg::Node::Text(text) => measure_text(text, place, options, raises),
            usvg::Node::Path(_) | usvg::Node::Image(_) => {}
        }
    }
}

fn measure_text(
    text: &usvg::Text,
    place: Transform,
    options: &usvg::Options<'_>,
    raises: &mut [Option<f32>],
) {
    if text.writing_mode() != usvg::WritingMode::LeftToRight {
        return;
    }
    let place = place.pre_concat(text.abs_transform());
    let (mut offset, mut last) = (0, 0.0);
    for chunk in text.chunks() {
        let start = chunk.y().unwrap_or(last);
        let moved = |to: usize| -> f32 { text.dy().iter().take(to).skip(offset).sum() };
        for span in chunk.spans() {
            let first = offset + chunk.text()[..span.start()].chars().count();
            let Some(BaselineShift::Number(number)) = span.baseline_shift().first() else {
                continue;
            };
            let turned = text.rotate().get(first).is_some_and(|angle| *angle != 0.0);
            let Some(slot) = raises.get_mut((*number as usize).wrapping_sub(1)) else {
                continue;
            };
            if turned || slot.is_some() {
                continue;
            }
            let y = start + moved(first + 1);
            *slot =
                Metrics::of(span.font(), options).map(|metrics| raise(span, &metrics, y, place));
        }
        let end = offset + chunk.text().chars().count();
        last = start + moved(end);
        offset = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector_image::Vector;

    /// The rows of the drawing of `text` that have ink: the first and the one after the last,
    /// with the alpha of the last at the letter's stem.
    fn rows(text: &str, density: u32) -> (u32, u8) {
        let (width, height) = (40 * density, 110 * density);
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='110' \
             font-family='Roboto'>{text}</svg>"
        );
        let vector = Vector::read(svg.as_bytes()).expect("svg");
        let pixels = vector.pixels(width, height).expect("pixels");
        let row = |y: u32| &pixels[(y * width * 4) as usize..][..width as usize * 4];
        let alpha = |y: u32| row(y).iter().skip(3).step_by(4).copied().max().unwrap_or(0);
        let last = (0..height).rev().find(|y| alpha(*y) > 8).expect("ink");
        (last + 1, alpha(last))
    }

    fn holds(cases: &[(&str, u32, u32)]) {
        for (text, one, two) in cases {
            for (density, expected) in [(1, *one), (2, *two)] {
                let (end, alpha) = rows(text, density);
                assert_eq!(end, expected, "{text} at {density}");
                assert!(alpha > 240, "{text} at {density} is cut: {alpha}");
            }
        }
    }

    #[test]
    fn baselines_come_from_the_rounded_metrics_as_in_chrome() {
        let aligned = |name: &str| {
            format!("<text x='4' y='60' font-size='25' dominant-baseline='{name}'>H</text>")
        };
        let shifted = |name: &str| {
            format!(
                "<text x='4' y='60' font-size='25'><tspan baseline-shift='{name}'>H</tspan></text>"
            )
        };
        holds(&[
            (&aligned("central"), 69, 137),
            (&aligned("hanging"), 78, 157),
            (&aligned("middle"), 67, 133),
            (&aligned("mathematical"), 72, 143),
            (&aligned("ideographic"), 54, 108),
            (&aligned("text-before-edge"), 83, 166),
            (&shifted("sub"), 75, 149),
            (&shifted("super"), 46, 91),
        ]);
    }

    #[test]
    fn text_stands_on_a_whole_pixel_of_the_screen() {
        holds(&[
            ("<text x='4' y='60.4' font-size='25'>H</text>", 60, 121),
            ("<text x='4' y='60.5' font-size='25'>H</text>", 61, 121),
            (
                "<text x='4' y='60' font-size='25'><tspan dy='.7'>H</tspan></text>",
                61,
                121,
            ),
            (
                "<text x='4' y='60' font-size='25'>\
                 <tspan alignment-baseline='central'>H</tspan></text>",
                69,
                137,
            ),
            (
                "<text x='4' y='40' font-size='17' transform='scale(1.5)' \
                 dominant-baseline='hanging'>H</text>",
                79,
                158,
            ),
        ]);
    }

    #[test]
    fn a_rule_that_selects_by_place_leaves_the_text_alone() {
        let read = |sheet: &str| {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg'><style>{sheet}</style>\
                 <text>a</text></svg>"
            );
            let document = roxmltree::Document::parse(&svg).expect("svg");
            Baselines::read(&svg, &document).is_some()
        };
        assert!(read(".a{fill:red} text{fill:blue}"));
        assert!(!read("tspan{fill:red}"));
        assert!(!read(".a{fill:red} text &gt; .b{fill:blue}"));
    }
}
