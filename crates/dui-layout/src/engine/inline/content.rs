//! Turns the inline nodes of a block into items and tokens.

use super::{
    atomic_token::atomic_box_root,
    collapse::collapse_across_boxes,
    collect::{Collector, Surroundings},
    flow_children::FlowInlineNode,
    items::{InlineItem, InlineToken},
    tokenize::{Tokens, tokenize},
};
use crate::{
    engine::{
        atomic_inline::known::KnownLayouts, bidi, glyph_space, hyphenation, inline_align, ruby,
        shaping, static_position, style_values::keyword, tab_stops, text_rules,
    },
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

/// Layout places the positioned descendants of an inline box only against a relatively or
/// sticky positioned one.
pub(in crate::engine) const INLINE_FILTER_HOLDS_POSITIONED: &str = "position: an inline box holds positioned \
     descendants through a filter; they are laid out against an outer containing block";
pub(in crate::engine) const SHADOW_ROOT_UNKNOWN: &str = "shadow root content is unknown";

pub(in crate::engine) fn inline_content_for(
    nodes: &[sm::Node],
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
    known: &KnownLayouts,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    let mut collector = Collector::new(measurer);
    collector.collect(
        nodes,
        Surroundings {
            inherited,
            env,
            item: None,
            direct: false,
        },
    );
    finish_inline(collector, nodes.first().map(|_| inherited), known)
}

pub(in crate::engine) fn inline_content_for_parts(
    parts: &[FlowInlineNode<'_>],
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
    known: &KnownLayouts,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    let mut collector = Collector::new(measurer);
    for part in parts {
        let around = Surroundings {
            inherited: &part.inherited,
            env,
            item: None,
            direct: false,
        };
        collector.collect(std::slice::from_ref(part.node), around);
    }
    finish_inline(collector, parts.first().map(|part| &part.inherited), known)
}

/// A run may begin in a box with `display: contents`. Its first child
/// supplies the paragraph direction and wrapping rules for the run.
fn finish_inline(
    collector: Collector<'_>,
    first: Option<&ComputedStyle>,
    known: &KnownLayouts,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    let Collector {
        mut items,
        mut chars,
        measurer,
    } = collector;

    static_position::hold_boxes_without_content(&items, &mut chars);
    let mut chars = collapse_across_boxes(&items, chars);
    if let Some(style) = first {
        bidi::resolve(&mut chars, &items, bidi::Paragraph::of(style), |item| {
            atomic_box_root(&items, item)
        });
    }
    glyph_space::mark_trailing(&mut chars);
    glyph_space::prepare(&mut chars, measurer);
    ruby::place(&mut chars, &items, measurer);

    let block_wraps = first.is_none_or(|style| {
        !matches!(
            keyword(&style.values, sm::StyleProperty::WhiteSpace),
            Some("nowrap" | "pre")
        )
    });
    let breaks = text_rules::Breaks::of(&chars, &items, block_wraps);
    let Tokens { mut tokens, spans } = tokenize(&mut items, &chars, &breaks, measurer, known);
    breaks.join(&mut tokens, &spans, &chars);
    text_rules::kern_spaces(&mut tokens, measurer);
    shaping::kern_letters(&items, &mut tokens, measurer);
    hyphenation::keep_last_word(&mut tokens);
    inline_align::resolve(&mut items, &mut tokens);
    tab_stops::read_columns(&mut tokens, measurer);
    (items, tokens)
}

#[cfg(test)]
mod tests {
    use super::inline_content_for;
    use crate::{
        engine::{
            atomic_inline::known::KnownLayouts,
            inline::lines::measure_inline_tokens,
            tests::{BrowserRoundedMetricsMeasurer, declaration, element, keyword, px, text},
        },
        measure::{DeterministicTextMeasurer, TextMeasure, TextMeasurer, TextStyle},
        style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment, compute_style},
    };
    use dui_core::source_model as sm;
    use std::collections::BTreeMap;

    #[test]
    fn one_style_keeps_the_same_paragraph_across_text_and_fragment_boundaries() {
        use super::{FlowInlineNode, inline_content_for_parts};
        let env = LayoutEnvironment {
            width: 390.0,
            height: 844.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::WhiteSpace, keyword("nowrap")),
                declaration(sm::StyleProperty::WritingDirection, keyword("rtl")),
            ],
            &ComputedStyle::default(),
            env,
        );
        let nodes = [
            text("first", "אב "),
            sm::Node::Fragment(sm::Fragment {
                id: "middle".into(),
                provides: None,
                children: vec![text("part", "  cd ")],
                location: element("source", "span", vec![]).location,
            }),
            text("last", " גד"),
        ];
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, empty) = inline_content_for(
            &[],
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        assert!(items.is_empty() && empty.is_empty());
        let parts = nodes.each_ref().map(|node| FlowInlineNode {
            node,
            inherited: inherited.clone(),
        });
        let (_, single) = inline_content_for(
            &nodes,
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        let (_, separate) =
            inline_content_for_parts(&parts, env, &mut measurer, &KnownLayouts::default());
        let line = |tokens: &[super::InlineToken]| {
            let text: String = tokens
                .iter()
                .flat_map(|token| &token.segments)
                .map(|segment| segment.text.as_str())
                .collect();
            let size = measure_inline_tokens(tokens, Some(5.0), false, false, 16.0, &[]);
            (text, size)
        };
        let (text, size) = line(&single);
        assert_eq!(text, "אב cd גד");
        assert_eq!((text, size), line(&separate));
        assert_eq!(
            size,
            measure_inline_tokens(&single, None, false, false, 16.0, &[])
        );
    }

    #[test]
    fn anywhere_has_its_own_minimum_but_uses_emergency_line_breaks() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let mut style = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let label = "abcdefghij";
        for rule in ["normal", "break-word", "anywhere"] {
            style
                .values
                .insert(sm::StyleProperty::OverflowWrap, keyword(rule));
            let (_, tokens) = inline_content_for(
                &[text("id", label)],
                &style,
                env,
                &mut measurer,
                &KnownLayouts::default(),
            );
            let measure =
                |limit, min, nowrap| measure_inline_tokens(&tokens, limit, min, nowrap, 12.0, &[]);
            let (max, height) = measure(None, false, false);
            let (min, _) = measure(None, true, false);
            assert_eq!(measure(None, true, true).0, max);
            assert_eq!(measure(Some(max / 2.0), false, true).0, max);
            if rule == "anywhere" {
                assert!((min * label.len() as f64 - max).abs() < 0.01);
            } else {
                assert_eq!(min, max);
            }
            let (_, narrow) = measure(Some(max / 2.0), false, false);
            assert_eq!(narrow > height, rule != "normal");
        }
    }

    #[test]
    fn word_break_reduces_min_content_without_losing_long_identifiers() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let label = "Ab9".repeat(128);
        let mut measurer = DeterministicTextMeasurer::default();
        let mut inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        for rule in ["normal", "break-all"] {
            inherited
                .values
                .insert(sm::StyleProperty::WordBreak, keyword(rule));
            let (_, tokens) = inline_content_for(
                &[text("id", &label)],
                &inherited,
                env,
                &mut measurer,
                &KnownLayouts::default(),
            );
            let (min, _) = measure_inline_tokens(&tokens, None, true, false, 12.0, &[]);
            let (max, _) = measure_inline_tokens(&tokens, None, false, false, 12.0, &[]);
            assert!(max > env.width);
            if rule == "normal" {
                assert_eq!(min, max);
            } else {
                assert!((min * label.len() as f64 - max).abs() < 0.01);
            }
            let output: String = tokens
                .iter()
                .flat_map(|token| &token.segments)
                .map(|segment| segment.text.as_str())
                .collect();
            assert_eq!(output, label);
        }
    }

    struct NormalMetricsMeasurer;

    impl TextMeasurer for NormalMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            TextMeasure {
                width: text.chars().count() as f64 * style.font.size * 0.5,
                height: 17.0,
                ascent: 13.0,
            }
        }
    }

    #[test]
    fn inline_normal_line_height_comes_from_the_measurer() {
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = NormalMetricsMeasurer;
        let (_, tokens) = inline_content_for(
            &[text("t1", "normal")],
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].line_height, 17.0);
        assert_eq!(tokens[0].segments[0].height, 17.0);
    }

    #[test]
    fn hyphenated_words_expose_soft_wrap_opportunities() {
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) = inline_content_for(
            &[text("t1", "dui-core")],
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        assert!(items.is_empty());
        assert_eq!(tokens.len(), 2);
        assert!(!tokens[0].space);
        assert!(!tokens[1].space);
        assert!(tokens[0].width < tokens[0].width + tokens[1].width);
    }

    #[test]
    fn atomic_inline_blocks_keep_spaces_together_and_include_box_extras() {
        let mut span = element("badge", "span", vec![text("badge-text", "None (0)")]);
        span.style = vec![
            declaration(
                sm::StyleProperty::Display,
                sm::StyleValue::Keyword {
                    value: "inline-block".to_owned(),
                },
            ),
            declaration(sm::StyleProperty::PaddingStart, px(8.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(8.0)),
            declaration(sm::StyleProperty::PaddingTop, px(2.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(2.0)),
            declaration(sm::StyleProperty::BorderStyle, keyword("solid")),
            declaration(sm::StyleProperty::BorderLeftWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderRightWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ];
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) = inline_content_for(
            &[sm::Node::Element(span)],
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        assert_eq!(items.len(), 1);
        assert!(items[0].atomic);
        assert_eq!(tokens.len(), 1);
        assert_eq!(
            tokens[0].segments.first().map(|segment| segment.width),
            Some(9.0)
        );
        assert_eq!(
            tokens[0].segments.last().map(|segment| segment.width),
            Some(9.0)
        );
        assert!((tokens[0].line_height - 25.2).abs() < 0.001);
        let layout_height = tokens[0]
            .segments
            .iter()
            .map(|segment| segment.layout_ascent + segment.layout_descent)
            .fold(0.0f64, f64::max);
        assert!((layout_height - 25.2).abs() < 0.001);
    }

    #[test]
    fn explicit_line_height_uses_integral_font_metrics_for_half_leading() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(13.5)),
                declaration(sm::StyleProperty::LineHeight, px(20.925)),
                declaration(sm::StyleProperty::FontFamily, keyword("sans")),
            ],
            &empty,
            env,
        );
        let mut mono = element("mono", "code", vec![text("mono-text", "code")]);
        mono.style
            .push(declaration(sm::StyleProperty::FontFamily, keyword("mono")));
        let nodes = vec![text("plain", "plain"), sm::Node::Element(mono)];
        let mut measurer = BrowserRoundedMetricsMeasurer;
        let (_, tokens) = inline_content_for(
            &nodes,
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        let (_, height) = measure_inline_tokens(&tokens, None, false, false, 20.925, &[]);
        assert!(
            (height - 20.925).abs() < 0.001,
            "raw fractional metrics would expand this mixed-font line to 21.275px; got {height}"
        );
    }

    struct FallbackAwareMetricsMeasurer;

    impl FallbackAwareMetricsMeasurer {
        const PRIMARY_ASCENT: f64 = 10.997314453125;
        const PRIMARY_DESCENT: f64 = 2.3994140625;
        const FALLBACK_ASCENT: f64 = 10.23752074688673;
        const FALLBACK_DESCENT: f64 = 3.41250691562891;

        fn uses_fallback(text: &str) -> bool {
            !text.is_ascii()
        }

        fn shaped_metrics(text: &str) -> (f64, f64) {
            if Self::uses_fallback(text) {
                (Self::FALLBACK_ASCENT, Self::FALLBACK_DESCENT)
            } else {
                (Self::PRIMARY_ASCENT, Self::PRIMARY_DESCENT)
            }
        }
    }

    impl TextMeasurer for FallbackAwareMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            let (ascent, descent) = Self::shaped_metrics(text);
            TextMeasure {
                width: text.chars().count() as f64 * 5.0,
                height: style.line_height.unwrap_or(ascent + descent),
                ascent,
            }
        }

        fn shaped_font_metrics(&mut self, text: &str, _style: &TextStyle) -> Option<(f64, f64)> {
            Some(Self::shaped_metrics(text))
        }

        fn first_available_font_metrics(&mut self, _style: &TextStyle) -> Option<(f64, f64)> {
            Some((Self::PRIMARY_ASCENT, Self::PRIMARY_DESCENT))
        }
    }

    #[test]
    fn explicit_line_height_ignores_glyph_fallback_font_metrics() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(11.375)),
                declaration(sm::StyleProperty::LineHeight, px(16.25)),
                declaration(sm::StyleProperty::FontFamily, keyword("primary")),
            ],
            &empty,
            env,
        );
        let nodes = vec![text("cjk", "한"), text("latin", ".")];
        let mut measurer = FallbackAwareMetricsMeasurer;
        let (_, tokens) = inline_content_for(
            &nodes,
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        let (_, height) = measure_inline_tokens(&tokens, None, false, false, 16.25, &[]);
        assert!(
            (height - 16.25).abs() < 0.001,
            "mixing first-font ascent with fallback descent would expand the line to 17.25px; got {height}"
        );
    }

    #[test]
    fn normal_line_height_keeps_shaped_fallback_font_metrics() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(11.375)),
                declaration(sm::StyleProperty::FontFamily, keyword("primary")),
            ],
            &empty,
            env,
        );
        let nodes = vec![text("cjk", "한"), text("latin", ".")];
        let mut measurer = FallbackAwareMetricsMeasurer;
        let (_, tokens) = inline_content_for(
            &nodes,
            &inherited,
            env,
            &mut measurer,
            &KnownLayouts::default(),
        );
        let fallback_line_height = 11.375 * 1.2;
        let (_, height) =
            measure_inline_tokens(&tokens, None, false, false, fallback_line_height, &[]);
        let expected = FallbackAwareMetricsMeasurer::PRIMARY_ASCENT
            + FallbackAwareMetricsMeasurer::FALLBACK_DESCENT;
        assert!(
            (height - expected).abs() < 0.001,
            "line-height: normal must keep shaped fallback metrics; expected {expected}, got {height}"
        );
    }
}
