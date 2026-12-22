//! The text, font, symbol and place of a list marker before its line is laid out.

use super::{
    bidi,
    inline::{
        items::{InlineChar, InlineToken},
        tokens::measured_token,
    },
    marker_image, marker_text,
    output::ListMarkerSymbol,
    text_rules,
    text_style::first_font_layout_metrics,
    zoom::positive_zoom,
};
use crate::{
    measure::{TextFont, TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment, value_length_px},
};
use dui_core::source_model as sm;

#[derive(Clone, Debug)]
pub(super) struct PreparedListMarker {
    pub(super) owner_id: String,
    pub(super) outside: bool,
    /// An outside marker at the right edge of a list item that runs to the left.
    pub(super) right_to_left: bool,
    pub(super) text: String,
    pub(super) style: TextStyle,
    pub(super) width: f64,
    pub(super) margin_start: f64,
    pub(super) margin_end: f64,
    pub(super) line_height: f64,
    pub(super) line_ascent: f64,
    pub(super) line_descent: f64,
    pub(super) content_ascent: f64,
    pub(super) content_descent: f64,
    pub(super) symbol: Option<ListMarkerSymbol>,
}

fn marker_style_keyword(value: &sm::StyleValue, property: &str) -> Result<String, String> {
    match value {
        sm::StyleValue::Keyword { value } => Ok(value.clone()),
        sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
        _ => Err(format!("marker {property} is not a proven keyword")),
    }
}

fn marker_style_px(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    property: &str,
) -> Result<f64, String> {
    match value {
        sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
        value => value_length_px(value, env, font_size, 0.0)
            .filter(|px| px.is_finite())
            .ok_or_else(|| format!("marker {property} is not a proven absolute length")),
    }
}

fn list_marker_text_style(
    font: &sm::ListMarkerFontResolved,
    env: LayoutEnvironment,
) -> Result<TextStyle, String> {
    let size = marker_style_px(&font.size, env, env.root_font_size, "font-size")?.max(0.1);
    let weight = match &font.weight {
        sm::StyleValue::Number { value } if value.is_finite() => *value,
        sm::StyleValue::Keyword { value } if value == "normal" => 400.0,
        sm::StyleValue::Keyword { value } if value == "bold" => 700.0,
        sm::StyleValue::Unresolved { reason, .. } => return Err(reason.clone()),
        _ => return Err("marker font-weight is not a proven numeric weight".to_owned()),
    };
    let letter_spacing = match &font.letter_spacing {
        sm::StyleValue::Keyword { value } if value == "normal" => 0.0,
        value => marker_style_px(value, env, size, "letter-spacing")?,
    };
    let line_height = match &font.line_height {
        sm::StyleValue::Keyword { value } if value == "normal" => None,
        sm::StyleValue::Number { value } if value.is_finite() => Some(value * size),
        value => Some(marker_style_px(value, env, size, "line-height")?),
    };
    let variant_numeric = marker_style_keyword(&font.variant_numeric, "font-variant-numeric")?;
    if !matches!(variant_numeric.as_str(), "normal" | "tabular-nums") {
        return Err(format!(
            "marker font-variant-numeric {variant_numeric:?} is unsupported"
        ));
    }
    Ok(TextStyle {
        font: TextFont {
            family: marker_style_keyword(&font.family, "font-family")?,
            size,
            weight,
            italic: marker_style_keyword(&font.style, "font-style")? == "italic",
            letter_spacing,
            word_spacing: 0.0,
            // Absent means the platform default. The UA ::marker value is explicit so
            // a measurer can distinguish proven tabular figures from an assumption.
            features: Vec::new(),
            variation_axes: Vec::new(),
            variant_numeric: (variant_numeric == "tabular-nums").then_some(variant_numeric.clone()),
            glyphs: None,
        },
        line_height,
        white_space: marker_style_keyword(&font.white_space, "white-space")?,
        overflow_wrap: "normal".to_owned(),
    })
}

fn transformed_marker_text(text: &str, transform: &str) -> Result<String, String> {
    Ok(match transform {
        "none" => text.to_owned(),
        "uppercase" => text.chars().flat_map(char::to_uppercase).collect(),
        "lowercase" => text.chars().flat_map(char::to_lowercase).collect(),
        other => {
            return Err(format!(
                "marker text-transform {other:?} is not modeled for marker layout"
            ));
        }
    })
}

pub(super) fn list_marker_geometry_entry(element: &sm::Element, reason: &str) -> String {
    let property =
        element
            .marker
            .as_deref()
            .map_or("listStyleType", |marker| match marker.content {
                sm::ListMarkerContent::Image { .. } => "listStyleImage",
                _ => "listStyleType",
            });
    format!("{property}: list marker geometry: {reason}")
}

fn resolved_marker_font(font: &sm::ListMarkerFont) -> Result<&sm::ListMarkerFontResolved, String> {
    match font {
        sm::ListMarkerFont::Resolved(font) => Ok(font),
        sm::ListMarkerFont::Unresolved { reason } => Err(reason.clone()),
    }
}

/// The vertical metrics a marker run gives the first line, and its natural width.
#[derive(Clone, Copy, Debug)]
pub(super) struct MarkerMetrics {
    width: f64,
    pub(super) content_ascent: f64,
    pub(super) content_descent: f64,
    pub(super) line_height: f64,
    pub(super) line_ascent: f64,
    pub(super) line_descent: f64,
    shaped_ascent: f64,
    shaped_descent: f64,
}

impl MarkerMetrics {
    pub(super) fn of(
        text: &str,
        style: &TextStyle,
        leading_share: Option<f64>,
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        let natural_style = TextStyle {
            line_height: None,
            ..style.clone()
        };
        let measured = measurer.measure(text, &natural_style, None);
        let (shaped_ascent, shaped_descent) = measurer
            .shaped_font_metrics(text, &natural_style)
            .unwrap_or((
                measured.ascent,
                (measured.height - measured.ascent).max(0.0),
            ));
        let (content_ascent, content_descent) =
            first_font_layout_metrics(measurer, &natural_style, (shaped_ascent, shaped_descent));
        let normal_line_height = measurer
            .font_metrics(&natural_style)
            .normal_line_height
            .unwrap_or(measured.height);
        let line_height = style.line_height.unwrap_or(normal_line_height).max(0.0);
        // The marker's leading follows the list item's `leadingDistribution`.
        let (line_ascent, line_descent) =
            text_rules::leading(content_ascent, content_descent, line_height, leading_share);
        Self {
            width: measured.width,
            content_ascent,
            content_descent,
            line_height,
            line_ascent,
            line_descent,
            shaped_ascent,
            shaped_descent,
        }
    }

    /// CSS 2.1 §10.8.1: with a normal line height the glyphs of other fonts make room for
    /// themselves.
    fn make_room_for_glyphs(&mut self) {
        self.line_ascent = self.line_ascent.max(self.shaped_ascent);
        self.line_descent = self.line_descent.max(self.shaped_descent);
        self.line_height = self.line_height.max(self.line_ascent + self.line_descent);
    }

    pub(super) fn check(&self) -> Result<(), String> {
        let all = [
            self.content_ascent,
            self.content_descent,
            self.line_ascent,
            self.line_descent,
        ];
        if all.iter().all(|value| value.is_finite() && *value >= 0.0) {
            Ok(())
        } else {
            Err("list marker font metrics are not finite".to_owned())
        }
    }
}

/// Resolve a modeled marker into a measured atomic text run. Layout uses this run as
/// first-line input, then moves its fragments into a generated `list-marker` box.
/// The side of the box of a disclosure triangle and the space after it inside a line, in
/// ems. The triangle stands on the baseline (measured in Chrome).
const DISCLOSURE_SIDE: f64 = 0.66;
const DISCLOSURE_GAP: f64 = 0.4;

pub(super) fn prepare_list_marker(
    element: &sm::Element,
    env: LayoutEnvironment,
    leading_share: Option<f64>,
    right_to_left: bool,
    measurer: &mut dyn TextMeasurer,
) -> Result<Option<PreparedListMarker>, String> {
    let Some(marker) = element.marker.as_deref() else {
        return Ok(None);
    };
    let outside = match &marker.position {
        sm::ListMarkerPosition::Outside => true,
        sm::ListMarkerPosition::Inside => false,
        sm::ListMarkerPosition::Unresolved { reason } => return Err(reason.clone()),
    };
    let (text, counter_style) = match &marker.content {
        sm::ListMarkerContent::None => return Ok(None),
        sm::ListMarkerContent::Text {
            text,
            counter_style,
        } => (text.clone(), counter_style.clone()),
        sm::ListMarkerContent::Image {
            image,
            from_content,
        } => {
            let text_style = list_marker_text_style(resolved_marker_font(&marker.font)?, env)?;
            return marker_image::prepare(
                element,
                (image, *from_content),
                text_style,
                (outside, right_to_left && outside),
                env,
                leading_share,
                measurer,
            )
            .map(Some);
        }
        sm::ListMarkerContent::Unresolved { reason } => return Err(reason.clone()),
    };
    let font = resolved_marker_font(&marker.font)?;
    let transform = marker_style_keyword(&font.text_transform, "text-transform")?;
    let text = transformed_marker_text(&text, &transform)?;
    let right_to_left = right_to_left && outside;
    let text = if outside {
        marker_text::seen(&text, right_to_left)
    } else {
        text
    };
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().any(|ch| matches!(ch, '\n' | '\r')) {
        return Err("list marker forced line breaks are not modeled".to_owned());
    }
    let text_style = list_marker_text_style(font, env)?;
    if !matches!(text_style.white_space.as_str(), "pre" | "nowrap") {
        return Err(format!(
            "list marker white-space {:?} fragmentation is not modeled",
            text_style.white_space
        ));
    }
    let mut metrics = MarkerMetrics::of(&text, &text_style, leading_share, measurer);
    if text_style.line_height.is_none()
        && (counter_style.as_deref()).is_none_or(|kind| !marker_text::drawn(kind))
    {
        metrics.make_room_for_glyphs();
    }
    let MarkerMetrics {
        content_ascent,
        content_descent,
        line_height,
        line_ascent,
        line_descent,
        ..
    } = metrics;
    let mut width = metrics.width;

    // Counter Styles 3 lets the UA render the three symbolic predefined styles with a
    // UA-chosen image or font. The modeled symbolic shape advances in thirds of the
    // first-font ascent with a small padding, rather than exposing the counter character
    // and suffix as ordinary element-font text advances. The integer progression is the
    // same fixed-point progression used by the reference engine: the shape itself is
    // half of two-thirds of the ascent (rounded up), with one pixel of padding on each
    // inline side.
    let mut symbol = None;
    let mut symbolic_offset = 0.0;
    let zoom = positive_zoom(env.zoom);
    if let Some(kind) = counter_style
        .as_deref()
        .filter(|kind| matches!(*kind, "disc" | "circle" | "square"))
    {
        let ascent = content_ascent.max(0.0) as i64;
        let offset = ascent * 2 / 3;
        let shape_size = (offset + 1) / 2;
        symbolic_offset = offset as f64;
        width = shape_size as f64 + 2.0 * zoom;
        symbol = Some(ListMarkerSymbol {
            kind: kind.to_owned(),
            x: zoom,
            y: (3 * (ascent - offset) / 2) as f64,
            width: shape_size as f64,
            height: shape_size as f64,
            paint: None,
        });
    }
    let disclosure = counter_style
        .as_deref()
        .filter(|kind| matches!(*kind, "disclosure-open" | "disclosure-closed"));
    if let Some(kind) = disclosure {
        let side = DISCLOSURE_SIDE * text_style.font.size;
        width = side;
        symbol = Some(ListMarkerSymbol {
            kind: kind.to_owned(),
            x: 0.0,
            y: content_ascent - side,
            width: side,
            height: side,
            paint: None,
        });
    }
    let (margin_start, margin_end) = if disclosure.is_some() {
        if outside {
            (-width - 8.0 * zoom, 8.0 * zoom)
        } else {
            (0.0, DISCLOSURE_GAP * text_style.font.size)
        }
    } else if symbol.is_some() {
        if outside {
            (
                -symbolic_offset - 8.0 * zoom,
                symbolic_offset + 8.0 * zoom - width,
            )
        } else {
            (-zoom, text_style.font.size)
        }
    } else if outside {
        (-width, 0.0)
    } else {
        (0.0, 0.0)
    };
    if !width.is_finite() || width < 0.0 {
        return Err("list marker width is not finite".to_owned());
    }
    metrics.check()?;
    Ok(Some(PreparedListMarker {
        owner_id: element.id.clone(),
        outside,
        right_to_left,
        text,
        style: text_style,
        width,
        margin_start,
        margin_end,
        line_height,
        line_ascent,
        line_descent,
        content_ascent,
        content_descent,
        symbol,
    }))
}

/// One atomic line contribution for a marker. The UA rule's default `pre` white-space
/// makes the short generated run unbreakable, so a single token is the same inline
/// content the marker box would contribute; outside positioning then zeroes only its
/// horizontal advance while keeping its font metrics in the first line.
pub(super) fn list_marker_token(
    marker: &PreparedListMarker,
    list_item: &ComputedStyle,
    measurer: &mut dyn TextMeasurer,
) -> InlineToken {
    let mut chars: Vec<InlineChar> = marker
        .text
        .chars()
        .map(|ch| InlineChar {
            side: None,
            bidi: Default::default(),
            edge: None,
            rules: Default::default(),
            glyph: Default::default(),
            hyphen_after: None,
            tab: None,
            ch,
            break_all: false,
            item: None,
            node_id: Some(marker.owner_id.clone()),
            list_marker: true,
            style: marker.style.clone(),
        })
        .collect();
    if !marker.outside {
        // The user agent style isolates a marker; it takes the direction of the list item.
        bidi::resolve(
            &mut chars,
            &[],
            bidi::Paragraph::isolated(list_item),
            |_| None,
        );
    }
    let mut token = measured_token(&[], &chars, measurer, false);
    // The parts of a marker with text of two directions share its width.
    let measured: f64 = token.segments.iter().map(|segment| segment.width).sum();
    let share = if marker.outside || measured <= 0.0 {
        0.0
    } else {
        marker.width / measured
    };
    let single = token.segments.len() == 1 && !marker.outside;
    for segment in &mut token.segments {
        segment.width = if single {
            marker.width
        } else {
            segment.width * share
        };
        segment.height = marker.line_height;
        segment.ascent = marker.content_ascent;
        segment.layout_ascent = marker.line_ascent;
        segment.layout_descent = marker.line_descent;
        segment.break_widths.clear();
    }
    token.width = if marker.outside {
        0.0
    } else {
        (marker.margin_start + marker.width + marker.margin_end).max(0.0)
    };
    token.line_height = marker.line_height;
    token
}
