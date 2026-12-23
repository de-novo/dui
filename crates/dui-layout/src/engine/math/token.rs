//! The content of token elements and of spaces (MathML Core §3.2).

use super::{
    super::{
        inline::{collect::shown_text, white_space::collapse_white_space},
        solver::layout_units,
        text_style::text_style,
    },
    attribute::{boolean, length},
    edges::Styled,
    metrics::{Arrangement, Metrics, grid},
    operator::{Core, Form},
    part::Content,
    prepare::{Setter, Stretch},
};
use crate::controls::attribute;
use dui_core::source_model::{self as sm, StyleProperty as P};

pub(super) fn is_token(tag: &str) -> bool {
    matches!(tag, "mi" | "mn" | "mo" | "ms" | "mtext")
}

/// The text of a token as it is drawn, or nothing when there is more than text in it.
fn text(nodes: &[sm::Node], own: Styled<'_>) -> Option<String> {
    let mut out = String::new();
    for node in nodes {
        match node {
            sm::Node::Text(part) => out.push_str(&shown_text(part, own.style, &[])),
            sm::Node::Fragment(fragment) => out.push_str(&text(&fragment.children, own)?),
            sm::Node::Element(_)
            | sm::Node::Layer(_)
            | sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_)
            | sm::Node::Placeholder(_) => return None,
        }
    }
    Some(out)
}

/// The text of a token on its one line.
fn line(text: &str, own: Styled<'_>) -> String {
    let white_space = own.word(P::WhiteSpace).unwrap_or("normal");
    if matches!(white_space, "pre" | "pre-wrap" | "break-spaces") {
        return text.to_owned();
    }
    collapse_white_space(text, white_space)
        .trim_matches([' ', '\t', '\n', '\r', '\u{c}'])
        .to_owned()
}

/// The text of a token as it is written, before `text-transform`.
fn untransformed(element: &sm::Element, own: Styled<'_>) -> Option<String> {
    let mut style = own.style.clone();
    style.values.remove(&P::TextTransform);
    let written = Styled {
        style: &style,
        ..own
    };
    text(&element.children, written).map(|text| line(&text, written))
}

/// The operator an `mo` element is, with the text it was written with.
pub(super) fn core(element: &sm::Element, own: Styled<'_>) -> Core {
    let units = (own.env, own.font_size());
    let form = attribute(element, "form").and_then(|form| {
        [
            ("infix", Form::Infix),
            ("prefix", Form::Prefix),
            ("postfix", Form::Postfix),
        ]
        .into_iter()
        .find_map(|(name, value)| form.eq_ignore_ascii_case(name).then_some(value))
    });
    Core {
        text: untransformed(element, own),
        asked: form,
        placed: None,
        before: length(element, "lspace", units),
        after: length(element, "rspace", units),
        stretchy: boolean(element, "stretchy"),
        symmetric: boolean(element, "symmetric"),
        large: boolean(element, "largeop"),
        movable_limits: boolean(element, "movablelimits"),
        em: text_style(own.style, own.env).font.size,
    }
}

/// How far below its place a glyph is drawn so that its middle is that of what it stretches
/// to (§3.2.4.3).
fn lowered(size: Metrics, stretch: Stretch, axis: f64) -> f64 {
    let (up, down) = if stretch.symmetric {
        let half = (stretch.ascent - axis).max(stretch.descent + axis);
        (half + axis, half - axis)
    } else {
        (stretch.ascent, stretch.descent)
    };
    ((size.ascent - size.descent) - (up - down)) / 2.0
}

impl Setter<'_> {
    /// The content of a token with only text, or nothing for one with elements in it.
    pub(super) fn token(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        stretch: Option<Stretch>,
    ) -> Option<Content> {
        let text = line(&text(&element.children, own)?, own);
        let core = (element.tag == "mo").then(|| core(element, own));
        let mut size = self.ink(&text, &untransformed(element, own)?, own);
        let baseline = size.ascent;
        if let Some(stretch) = stretch
            && text.chars().count() == 1
        {
            let axis = self.font(own).axis_height;
            let down = lowered(size, stretch, grid(axis));
            if stretch.ascent + stretch.descent > size.ascent + size.descent + 1.0 {
                let reason = "stretchy: the glyph is drawn at its normal size";
                self.notes.reason(&element.id, reason);
            }
            size.ascent -= down;
            size.descent += down;
        }
        Some(Content {
            arrangement: Arrangement {
                size,
                ..Arrangement::default()
            },
            others: element.children.clone(),
            baseline: Some(baseline),
            core,
            space: element.tag == "mtext",
            ..Content::default()
        })
    }

    /// The box of a token. As in Chrome only its width is that of the letters `text-transform`
    /// shows; its ink is that of the text as it is `written`.
    fn ink(&mut self, text: &str, written: &str, own: Styled<'_>) -> Metrics {
        if text.is_empty() {
            return Metrics::default();
        }
        let style = text_style(own.style, own.env);
        let measure = self.measurer.measure(text, &style, None);
        let ink = self.measurer.math_ink(written, &style);
        let (ascent, descent) = ink
            .map_or((measure.ascent, measure.height - measure.ascent), |ink| {
                (grid(ink.ascent), grid(ink.descent))
            });
        Metrics {
            width: layout_units(measure.width),
            ascent,
            descent,
        }
    }

    /// `mspace`: its width and height are declared, its ascent is that of the attribute.
    pub(super) fn space(&mut self, element: &sm::Element, own: Styled<'_>) -> Content {
        let units = (own.env, own.font_size());
        let ascent = length(element, "height", units)
            .and_then(super::attribute::Length::absolute)
            .map_or(0.0, |px| px.max(0.0));
        Content {
            arrangement: Arrangement {
                size: Metrics {
                    ascent,
                    ..Metrics::default()
                },
                ..Arrangement::default()
            },
            space: true,
            ..Content::default()
        }
    }
}
