//! Owns typing the value one declaration gives a property.

use super::{
    super::{P, V, gap_shorthand, modules, shorthand, uniform_gap},
    rules::Rule,
    sheet::Sheet,
};
use dui_core::source_model as m;
use dui_css::evaluation::font_family_value;
use dui_css::evaluation::font_size_token;
use dui_css::evaluation::length_operand;
use dui_css::evaluation::model_length;
use dui_css::evaluation::parse_box_shadow;
use dui_css::evaluation::parse_font_shorthand;
use dui_css::evaluation::resolve_embedded_vars;
use dui_css::properties::BORDER_STYLES;
use dui_css::properties::EDGES;
use dui_css::properties::alpha_mix;
use dui_css::properties::edge_properties;
use dui_css::properties::flex_basis;
use dui_css::properties::four_sides;
use std::collections::BTreeMap;

impl<'a> Sheet<'a> {
    pub(super) fn value(
        &self,
        property: P,
        rule: &Rule<'_>,
        vars: &BTreeMap<&str, Option<&str>>,
    ) -> Option<V> {
        if property == P::FontFamily && rule.name != "font" {
            return font_family_value(rule.value, vars);
        }
        if property == P::FillLayers {
            if rule.name == "background" {
                let raw = if rule.value.contains("var(") {
                    std::borrow::Cow::Owned(resolve_embedded_vars(rule.value, vars, 0)?)
                } else {
                    std::borrow::Cow::Borrowed(rule.value)
                };
                return super::super::fill::parse_shorthand(raw.as_ref())
                    .map(|layers| V::FillLayers { layers });
            }
            if matches!(
                rule.name,
                "background-image"
                    | "background-size"
                    | "background-position"
                    | "background-repeat"
                    | "background-origin"
                    | "background-clip"
            ) {
                let raw = rule.fill_context.as_deref().unwrap_or(rule.value);
                let raw = if raw.contains("var(") {
                    std::borrow::Cow::Owned(resolve_embedded_vars(raw, vars, 0)?)
                } else {
                    std::borrow::Cow::Borrowed(raw)
                };
                return super::super::fill::parse_context(raw.as_ref())
                    .map(|layers| V::FillLayers { layers });
            }
            return None;
        }
        if rule.name == "box-shadow" && property == P::BoxShadow {
            return parse_box_shadow(rule.value, vars).map(|value| V::Keyword { value });
        }
        let raw = rule.value;
        let raw = if raw.contains("var(") {
            std::borrow::Cow::Owned(resolve_embedded_vars(raw, vars, 0)?)
        } else {
            std::borrow::Cow::Borrowed(raw)
        };
        let raw = raw.as_ref();
        if raw == "inherit" {
            return Some(V::Keyword { value: raw.into() });
        }
        if property == P::TextShadow {
            return dui_css::evaluation::text_shadow(raw);
        }
        if property == P::BackgroundClip {
            if rule.name == "background-clip" {
                return matches!(raw, "border-box" | "padding-box" | "content-box" | "text")
                    .then(|| V::Keyword { value: raw.into() });
            }
            if rule.name == "background" {
                let layers = super::super::fill::parse_shorthand(raw)?;
                if layers.is_empty() {
                    let explicit_box = ["border-box", "padding-box", "content-box", "text"]
                        .iter()
                        .any(|name| raw.split_ascii_whitespace().any(|word| word == *name));
                    return (!explicit_box).then(|| V::Keyword {
                        value: "border-box".into(),
                    });
                }
                let first = layers.first()?.clip.unwrap_or(m::FillBox::BorderBox);
                let keyword = match first {
                    m::FillBox::BorderBox => "border-box",
                    m::FillBox::PaddingBox => "padding-box",
                    m::FillBox::ContentBox => "content-box",
                    // Only mask layers leave a layer unclipped.
                    m::FillBox::NoClip => return None,
                };
                return layers
                    .iter()
                    .all(|layer| layer.clip.unwrap_or(m::FillBox::BorderBox) == first)
                    .then(|| V::Keyword {
                        value: keyword.into(),
                    });
            }
            return None;
        }
        if rule.name == "font" {
            let font = parse_font_shorthand(raw)?;
            return match property {
                P::FontSize => super::super::length(font.size).or_else(|| {
                    font_size_token(font.size).then(|| V::Keyword {
                        value: font.size.into(),
                    })
                }),
                P::LineHeight => model_length(property, font.line_height?, vars),
                P::FontFamily => Some(V::Keyword {
                    value: font.family.into(),
                }),
                P::FontWeight => {
                    let weight = font.weight.unwrap_or("normal");
                    let value = match weight {
                        "normal" => 400.0,
                        "bold" => 700.0,
                        numeric => numeric.parse::<f64>().ok()?,
                    };
                    Some(V::Number { value })
                }
                _ => None,
            };
        }
        if rule.name == "position" {
            return matches!(raw, "static" | "relative" | "absolute" | "fixed" | "sticky")
                .then(|| V::Keyword { value: raw.into() });
        }
        if property == P::BoxSizing {
            return matches!(raw, "content-box" | "border-box")
                .then(|| V::Keyword { value: raw.into() });
        }
        if rule.name == "translate" && property == P::Transform {
            return super::super::translate_value(raw, |part| length_operand(part, vars));
        }
        if rule.name == "z-index" {
            return if raw == "auto" {
                Some(V::Keyword { value: raw.into() })
            } else {
                raw.parse::<i32>()
                    .ok()
                    .map(|v| V::Number { value: v.into() })
            };
        }
        if matches!(property, P::Top | P::Right | P::Bottom | P::Left) {
            let side = match property {
                P::Right => 1,
                P::Bottom => 2,
                P::Left => 3,
                _ => 0,
            };
            let token = if rule.name == "inset" {
                four_sides(raw)?[side]
            } else if matches!(rule.name, "top" | "right" | "bottom" | "left") {
                raw
            } else {
                return None;
            };
            return model_length(property, token, vars)
                .filter(|value| matches!(value, V::Length { .. } | V::Clamp { .. }));
        }
        if let Some(i) = [
            P::BorderTopLeftRadius,
            P::BorderTopRightRadius,
            P::BorderBottomRightRadius,
            P::BorderBottomLeftRadius,
        ]
        .iter()
        .position(|p| *p == property)
        {
            let token = if rule.name == "border-radius" {
                four_sides(raw)?[i]
            } else {
                raw
            };
            return model_length(property, token, vars)
                .filter(|value| matches!(value, V::Length { .. } | V::Clamp { .. }));
        }
        if rule.name == "background-image" {
            let (first, last) = raw
                .strip_prefix("radial-gradient(")?
                .strip_suffix(')')?
                .split_once(',')?;
            let (ink, radius) = first.trim().rsplit_once(' ')?;
            if last.trim().strip_prefix("transparent ")? != radius {
                return None;
            }
            let ink = if let Some(key) = ink.strip_prefix("var(").and_then(|s| s.strip_suffix(')'))
            {
                vars.get(key.trim()).copied().flatten()?
            } else {
                ink
            };
            let color = super::super::color(ink)?;
            let radius = uniform_gap(radius)?;
            return Some(if property == P::DotColor {
                color
            } else {
                radius
            });
        }
        if rule.name == "background-size" {
            let mut tokens = raw.split_ascii_whitespace();
            let w = uniform_gap(tokens.next()?)?;
            let h = uniform_gap(tokens.next()?)?;
            if tokens.next().is_some() {
                return None;
            }
            return Some(if property == P::TileWidth { w } else { h });
        }
        if rule.name == "box-shadow" {
            // Read a single local layer back from the canonical keyword. Splitting the
            // authored text on whitespace drops every layer once a color function or a
            // comma appears, and it would accept `rem` / `currentcolor` that the model
            // keeps unresolved. A multi-layer list stays on `boxShadow` alone.
            let V::Keyword { value } = dui_css::cascade::typed_value("box-shadow", raw) else {
                return None;
            };
            if value.contains(',') {
                return None;
            }
            let parts: Vec<_> = value
                .split_ascii_whitespace()
                .filter(|token| *token != "inset")
                .collect();
            let (color, lengths) = parts.split_last()?;
            let color = super::super::color(color)?;
            let (x, y, blur, spread) = match lengths {
                [x, y] => (*x, *y, "0", "0"),
                [x, y, b] => (*x, *y, *b, "0"),
                [x, y, b, s] => (*x, *y, *b, *s),
                _ => return None,
            };
            let offset = |v| {
                super::super::spacing_value("margin", v)
                    .filter(|n| matches!(n,V::Length{unit,..} if *unit!=m::LengthUnit::Percent))
            };
            let values = [
                offset(x)?,
                offset(y)?,
                offset(blur)?,
                offset(spread)?,
                color,
            ];
            if matches!(values[2],V::Length{value,..} if value<0.) {
                return None;
            }
            let index = [
                P::ShadowX,
                P::ShadowY,
                P::ShadowBlur,
                P::ShadowSpread,
                P::ShadowColor,
            ]
            .iter()
            .position(|p| *p == property)?;
            return Some(values[index].clone());
        }
        if matches!(rule.name, "padding-block" | "margin-block") && self.horizontal_block {
            let trimmed = raw.trim();
            if trimmed.starts_with("calc(") && trimmed.ends_with(')') {
                let value = model_length(property, trimmed, vars)?;
                return (rule.name.starts_with("margin")
                    || super::super::nonnegative_length(&value))
                .then_some(value);
            }
            let mut parts = raw.split_ascii_whitespace();
            let first = parts.next()?;
            let last = parts.next().unwrap_or(first);
            if parts.next().is_some() {
                return None;
            }
            return super::super::spacing_value(
                rule.name,
                if matches!(property, P::PaddingTop | P::MarginTop) {
                    first
                } else {
                    last
                },
            );
        }
        if rule.name == "flex" {
            let parts: Vec<_> = raw.split_ascii_whitespace().collect();
            let (grow, shrink, basis) = match parts.as_slice() {
                ["none"] => ("0", "0", "auto"),
                ["initial"] => ("0", "1", "auto"),
                ["auto"] => ("1", "1", "auto"),
                [g] if super::super::grow_factor(g).is_some() => (*g, "1", "0%"),
                [b] => ("1", "1", *b),
                [g, s] if super::super::grow_factor(s).is_some() => (*g, *s, "0%"),
                [g, b] => (*g, "1", *b),
                [g, s, b] => (*g, *s, *b),
                _ => return None,
            };
            let grow = super::super::grow_factor(grow)?;
            let shrink = super::super::grow_factor(shrink)?;
            let basis = flex_basis(basis)?;
            return Some(if property == P::Grow {
                grow
            } else if property == P::Shrink {
                shrink
            } else {
                basis
            });
        }
        if property == P::Shrink {
            return super::super::grow_factor(raw);
        }
        if property == P::FlexBasis {
            return flex_basis(raw);
        }
        if matches!(property, P::RowGap | P::ColumnGap) && !raw.starts_with("calc(") {
            let mut parts = raw.split_ascii_whitespace();
            let row = uniform_gap(parts.next()?)?;
            let col = parts
                .next()
                .map(uniform_gap)
                .unwrap_or_else(|| Some(row.clone()))?;
            if parts.next().is_some() {
                return None;
            }
            return Some(if property == P::RowGap { row } else { col });
        }
        if matches!(property, P::Display | P::OverflowX) {
            let valid = if property == P::Display {
                matches!(
                    raw,
                    "grid" | "flex" | "inline-flex" | "inline-block" | "block" | "inline" | "none"
                )
            } else {
                matches!(raw, "visible" | "auto" | "scroll" | "hidden" | "clip")
            };
            return valid.then(|| V::Keyword { value: raw.into() });
        }
        if matches!(property, P::TransformOriginX | P::TransformOriginY)
            && rule.name == "transform-origin"
        {
            let (x, y) = super::super::transform_origin(raw)?;
            return Some(if property == P::TransformOriginX {
                x
            } else {
                y
            });
        }
        if rule.name == "grid-template" {
            let parts = dui_css::value::grid_template_shorthand(raw).ok()?;
            return if property == P::GridTemplateColumns {
                matches!(parts.columns, V::Tracks { .. }).then_some(parts.columns)
            } else if property == P::GridTemplateRows {
                matches!(parts.rows, V::Tracks { .. }).then_some(parts.rows)
            } else if property == P::GridTemplateAreas {
                matches!(parts.areas, V::GridAreas { .. } | V::Keyword { .. })
                    .then_some(parts.areas)
            } else {
                None
            };
        }
        if rule.name == "grid" {
            let parts = dui_css::value::grid_shorthand(raw).ok()?;
            return if property == P::GridTemplateColumns {
                matches!(parts.columns, V::Tracks { .. }).then_some(parts.columns)
            } else if property == P::GridTemplateRows {
                matches!(parts.rows, V::Tracks { .. }).then_some(parts.rows)
            } else if property == P::GridTemplateAreas {
                matches!(parts.areas, V::GridAreas { .. } | V::Keyword { .. })
                    .then_some(parts.areas)
            } else if property == P::GridAutoFlow {
                matches!(parts.auto_flow, V::Keyword { .. }).then_some(parts.auto_flow)
            } else if property == P::GridAutoColumns {
                matches!(parts.auto_columns, V::Tracks { .. }).then_some(parts.auto_columns)
            } else if property == P::GridAutoRows {
                matches!(parts.auto_rows, V::Tracks { .. }).then_some(parts.auto_rows)
            } else {
                None
            };
        }
        if property == P::GridTemplateAreas {
            return (rule.name == "grid-template-areas")
                .then(|| dui_css::declaration(rule.name, raw).map(|(_, value)| value))
                .flatten();
        }
        if matches!(
            property,
            P::GridAutoFlow | P::GridAutoColumns | P::GridAutoRows
        ) {
            return dui_css::declaration(rule.name, raw).map(|(_, value)| value);
        }
        if rule.name == "grid-template-columns"
            && matches!(property, P::GridTemplateColumns | P::GridColumnMinimum)
            && let Some((properties, value)) = modules::declaration(rule.name, raw)
        {
            return properties.contains(&property).then_some(value);
        }
        if matches!(property, P::GridTemplateColumns | P::GridTemplateRows) {
            return super::super::grid_tracks(raw);
        }
        if matches!(
            property,
            P::GridColumnStart | P::GridColumnEnd | P::GridRowStart | P::GridRowEnd
        ) {
            let index = if property == P::GridRowStart {
                0
            } else if property == P::GridColumnStart {
                1
            } else if property == P::GridRowEnd {
                2
            } else {
                3
            };
            let end = matches!(property, P::GridColumnEnd | P::GridRowEnd);
            let token = if rule.name == "grid-area" {
                super::super::grid_area_lines(raw)?[index]
            } else if (rule.name == "grid-column"
                && matches!(property, P::GridColumnStart | P::GridColumnEnd))
                || (rule.name == "grid-row" && matches!(property, P::GridRowStart | P::GridRowEnd))
            {
                super::super::grid_line_pair(raw)?[usize::from(end)]
            } else if matches!(
                rule.name,
                "grid-row-start" | "grid-column-start" | "grid-row-end" | "grid-column-end"
            ) {
                raw
            } else {
                return None;
            };
            return super::super::grid_line_value(token, end);
        }
        if property == P::GridColumnMinimum {
            return None;
        }
        if rule.name == "flex-flow" {
            let (direction, wrap) = dui_css::value::flex_flow(raw)?;
            let (name, value) = if property == P::Direction {
                ("flex-direction", direction.unwrap_or("row"))
            } else {
                ("flex-wrap", wrap.unwrap_or("nowrap"))
            };
            return modules::declaration(name, value).map(|(_, v)| v);
        }
        if property == P::BackdropBlur {
            return super::super::size_value(
                P::BorderWidth,
                raw.strip_prefix("blur(")?.strip_suffix(')')?,
            );
        }
        if matches!(property, P::Background | P::Color) && raw.starts_with("color-mix(") {
            return alpha_mix(raw, vars);
        }
        if property == P::WordBreak {
            let value = dui_css::typed_value("word-break", raw);
            return m::accepts_style_value(property, &value).then_some(value);
        }
        let keywords: &[&str] = match property {
            P::ColorScheme => &["normal", "light", "dark"],
            P::BorderCollapse => &["collapse", "separate"],
            P::CaptionSide => &["top", "bottom"],
            P::OverflowWrap => &["normal", "break-word", "anywhere"],
            P::VerticalAlign => &[
                "baseline",
                "top",
                "middle",
                "bottom",
                "text-top",
                "text-bottom",
                "sub",
                "super",
            ],
            P::TextTransform => &["none", "uppercase", "lowercase", "capitalize"],
            P::WhiteSpace => &[
                "normal",
                "pre",
                "nowrap",
                "pre-wrap",
                "pre-line",
                "break-spaces",
            ],
            P::TextAlign => &[
                "start",
                "end",
                "left",
                "right",
                "center",
                "justify",
                "-webkit-left",
                "-webkit-center",
                "-webkit-right",
            ],
            _ => &[],
        };
        if !keywords.is_empty() {
            return keywords
                .contains(&raw)
                .then(|| V::Keyword { value: raw.into() });
        }
        if edge_properties(rule.name).is_some() {
            let general = [P::BorderWidth, P::BorderColor, P::BorderStyle];
            let role = general.iter().position(|p| *p == property).or_else(|| {
                EDGES
                    .iter()
                    .find_map(|(_, props)| props.iter().position(|p| *p == property))
            })?;
            if general.contains(&property)
                && EDGES.iter().any(|(side, _)| rule.name.starts_with(side))
            {
                return None;
            }
            if rule.name.ends_with("-width") {
                return super::super::size_value(P::BorderWidth, raw);
            }
            if rule.name.ends_with("-color") {
                return super::super::color(raw).or_else(|| alpha_mix(raw, vars));
            }
            if rule.name.ends_with("-style") {
                return BORDER_STYLES
                    .contains(&raw)
                    .then(|| V::Keyword { value: raw.into() });
            }

            let mut width = None;
            let mut style = None;
            let (prefix, mix) = if let Some((prefix, mix)) = raw.split_once("color-mix(") {
                (prefix, Some(alpha_mix(&format!("color-mix({mix}"), vars)?))
            } else {
                (raw, None)
            };
            let mut color = mix;
            for word in prefix.split_ascii_whitespace() {
                let word = if let Some(name) =
                    word.strip_prefix("var(").and_then(|s| s.strip_suffix(')'))
                {
                    vars.get(name.trim()).copied().flatten()?
                } else {
                    word
                };
                if let Some(c) = super::super::color(word) {
                    if color.replace(c).is_some() {
                        return None;
                    }
                } else if matches!(
                    word,
                    "solid"
                        | "dashed"
                        | "dotted"
                        | "double"
                        | "groove"
                        | "ridge"
                        | "inset"
                        | "outset"
                        | "none"
                        | "hidden"
                ) {
                    if style.replace(word).is_some() {
                        return None;
                    }
                } else {
                    let v = super::super::size_value(P::BorderWidth, word)?;
                    if width.replace(v).is_some() {
                        return None;
                    }
                }
            }
            return match role {
                0 => width,
                1 => color,
                _ => Some(V::Keyword {
                    value: style.unwrap_or("none").into(),
                }),
            };
        }
        let name = match rule.name {
            "grid-gap" => "gap",
            "background" => "background-color",
            name => name,
        };
        if property == P::BorderRadius && rule.name != "border-radius" {
            return None;
        }
        if let Some(sides) = super::super::alignment_shorthand(name, raw) {
            return sides
                .into_iter()
                .find(|(p, _)| *p == property)
                .map(|(_, v)| v);
        }
        if let Some(sides) = gap_shorthand(name, raw).or_else(|| shorthand(name, raw)) {
            return sides
                .into_iter()
                .find(|(p, _)| *p == property)
                .map(|(_, v)| v);
        }
        if matches!(
            property,
            P::Gap
                | P::RowGap
                | P::ColumnGap
                | P::PaddingTop
                | P::PaddingBottom
                | P::PaddingStart
                | P::PaddingEnd
                | P::MarginTop
                | P::MarginBottom
                | P::MarginStart
                | P::MarginEnd
                | P::Width
                | P::Height
                | P::MinWidth
                | P::MaxWidth
                | P::MinHeight
                | P::MaxHeight
                | P::BorderWidth
                | P::BorderRadius
                | P::FontSize
                | P::LineHeight
                | P::LetterSpacing
                | P::WordSpacing
        ) && let Some(value) = model_length(property, raw, vars)
        {
            return Some(value);
        }
        if name != "gap" || !raw.starts_with("calc(") {
            let (props, value) = modules::declaration(name, raw)?;
            return props.contains(&property).then_some(value);
        }
        let calc = raw.strip_prefix("calc(")?.strip_suffix(')')?;
        let (variable, factor) = calc.split_once('*')?;
        let factor = factor.trim().parse::<f64>().ok()?;
        let name = variable
            .trim()
            .strip_prefix("var(")?
            .strip_suffix(')')?
            .trim();
        let V::Length { value, unit } = uniform_gap(vars.get(name).copied().flatten()?)? else {
            return None;
        };
        let value = value * factor;
        (value.is_finite() && value >= 0.).then_some(V::Length { value, unit })
    }
}

pub(super) fn final_typed_value(value: V) -> Option<Box<V>> {
    (!matches!(value, V::Token { .. } | V::Unresolved { .. })).then_some(Box::new(value))
}

#[cfg(test)]
mod tests {
    use crate::style::built::test_support::{apply_built, length_declaration};

    #[test]
    fn implicit_grid_longhands_use_built_css() {
        use dui_core::source_model::{StyleProperty as P, StyleValue as V};
        let el = apply_built(
            ".x{display:grid;grid-auto-flow:column;grid-auto-columns:2rem 1fr;grid-auto-rows:auto}",
            r#"export function A() { return <div className="x" />; }"#,
            "div",
            Some("x"),
        );
        assert!(
            matches!(length_declaration(&el, P::GridAutoFlow), Some(V::Keyword { value }) if value == "column")
        );
        assert!(
            matches!(length_declaration(&el, P::GridAutoColumns), Some(V::Tracks { tracks }) if tracks.len() == 2)
        );
        assert!(
            matches!(length_declaration(&el, P::GridAutoRows), Some(V::Tracks { tracks }) if tracks.len() == 1)
        );
    }

    #[test]
    fn grid_template_rows_parse_literal_tracks() {
        let el = apply_built(
            ".x{display:grid;grid-template-rows:minmax(0,1fr) auto auto}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::GridTemplateRows) {
            Some(dui_core::source_model::StyleValue::Tracks { tracks }) => {
                assert_eq!(tracks.len(), 3);
                assert!(matches!(
                    tracks[0],
                    dui_core::source_model::GridTrack::MinMax(_)
                ));
                assert!(matches!(
                    tracks[1],
                    dui_core::source_model::GridTrack::Keyword(
                        dui_core::source_model::GridTrackKeyword::Auto
                    )
                ));
                assert!(matches!(
                    tracks[2],
                    dui_core::source_model::GridTrack::Keyword(
                        dui_core::source_model::GridTrackKeyword::Auto
                    )
                ));
            }
            other => panic!("expected literal grid row tracks, got {other:?}"),
        }
    }

    #[test]
    fn built_grid_columns_emit_one_projection_only_for_known_values() {
        use dui_core::source_model::{StyleProperty as P, StyleValue as V};
        for (raw, expected) in [
            (
                "repeat(auto-fit,minmax(14rem,1fr))",
                Some(P::GridColumnMinimum),
            ),
            ("repeat(3,minmax(0,1fr))", Some(P::GridTemplateColumns)),
            ("minmax(0,1fr)", Some(P::GridTemplateColumns)),
            ("var(--unknown)", None),
            ("repeat(auto-fit,minmax(2 4px,1fr))", None),
        ] {
            let el = apply_built(
                &format!(".x{{display:grid;grid-template-columns:{raw}}}"),
                r#"export function A() { return <div className="x" />; }"#,
                "div",
                Some("x"),
            );
            let grid = el
                .style
                .iter()
                .filter(|d| matches!(d.property, P::GridColumnMinimum | P::GridTemplateColumns))
                .collect::<Vec<_>>();
            if let Some(property) = expected {
                assert_eq!(grid.len(), 1, "{raw} {grid:?}");
                assert_eq!(grid[0].property, property);
                assert_eq!(
                    dui_css::properties::grid_column_projection(&grid[0].value),
                    expected
                );
            } else {
                assert_eq!(grid.len(), 2, "{raw} {grid:?}");
                assert!(
                    grid.iter().all(|d| matches!(d.value, V::Unresolved { .. })),
                    "{raw} {grid:?}"
                );
            }
        }
    }

    #[test]
    fn grid_template_columns_parse_a_single_literal_minmax_track() {
        let el = apply_built(
            ".x{display:grid;grid-template-columns:minmax(0,1fr)}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        match length_declaration(
            &el,
            dui_core::source_model::StyleProperty::GridTemplateColumns,
        ) {
            Some(dui_core::source_model::StyleValue::Tracks { tracks }) => {
                assert_eq!(tracks.len(), 1);
                assert!(matches!(
                    tracks[0],
                    dui_core::source_model::GridTrack::MinMax(_)
                ));
            }
            other => panic!("expected a literal grid column track, got {other:?}"),
        }
    }

    #[test]
    fn grid_area_parse_numeric_lines_and_negative_end() {
        let el = apply_built(
            ".x{grid-area:1/1/-1}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        let value = |property| length_declaration(&el, property);
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridRowStart),
            Some(dui_core::source_model::StyleValue::Number { value: 1. })
        );
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridColumnStart),
            Some(dui_core::source_model::StyleValue::Number { value: 1. })
        );
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridRowEnd),
            Some(dui_core::source_model::StyleValue::Number { value: -1. })
        );
        assert_eq!(
            value(dui_core::source_model::StyleProperty::GridColumnEnd),
            Some(dui_core::source_model::StyleValue::Keyword {
                value: "auto".into()
            })
        );
    }

    #[test]
    fn grid_column_shorthand_parses_numeric_spans() {
        let el = apply_built(
            ".x{grid-column:span 2 / span 2}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        for property in [
            dui_core::source_model::StyleProperty::GridColumnStart,
            dui_core::source_model::StyleProperty::GridColumnEnd,
        ] {
            match length_declaration(&el, property) {
                Some(value) => assert_eq!(dui_css::value::numeric_grid_span(&value), Some(2.0)),
                None => panic!("expected grid span carrier for {property:?}"),
            }
        }
    }

    #[test]
    fn grid_row_shorthand_parses_single_value_span() {
        let el = apply_built(
            ".x{grid-row:span 3}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::GridRowStart) {
            Some(value) => assert_eq!(dui_css::value::numeric_grid_span(&value), Some(3.0)),
            None => panic!("expected grid row span carrier"),
        }
        assert_eq!(
            length_declaration(&el, dui_core::source_model::StyleProperty::GridRowEnd),
            Some(dui_core::source_model::StyleValue::Keyword {
                value: "auto".into()
            })
        );
    }

    #[test]
    fn transform_origin_parse_zero_lengths() {
        let el = apply_built(
            ".x{translate:1px;transform-origin:0 0}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        for property in [
            dui_core::source_model::StyleProperty::TransformOriginX,
            dui_core::source_model::StyleProperty::TransformOriginY,
        ] {
            assert_eq!(
                length_declaration(&el, property),
                Some(dui_core::source_model::StyleValue::Length {
                    value: 0.,
                    unit: dui_core::source_model::LengthUnit::Px,
                })
            );
        }
    }

    #[test]
    fn transform_origin_extracts_keyword_percentage_and_validated_three_value_forms() {
        let el = apply_built(
            ".x{transform-origin:right 20% 5px}",
            r#"export function A() {
                return <div className="x" />;
            }"#,
            "div",
            Some("x"),
        );
        assert_eq!(
            length_declaration(&el, dui_core::source_model::StyleProperty::TransformOriginX),
            Some(dui_core::source_model::StyleValue::Length {
                value: 100.,
                unit: dui_core::source_model::LengthUnit::Percent,
            })
        );
        assert_eq!(
            length_declaration(&el, dui_core::source_model::StyleProperty::TransformOriginY),
            Some(dui_core::source_model::StyleValue::Length {
                value: 20.,
                unit: dui_core::source_model::LengthUnit::Percent,
            })
        );
    }

    #[test]
    fn universal_preflight_box_sizing_is_a_stylesheet_declaration() {
        let el = apply_built(
            "@layer base{*,::before,::after{box-sizing:border-box}}",
            r#"export function A() {
                return <span />;
            }"#,
            "span",
            Some(""),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::BoxSizing) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "border-box")
            }
            other => panic!("expected universal preflight box sizing, got {other:?}"),
        }
    }

    #[test]
    fn box_sizing_parses_before_following_declarations() {
        let el = apply_built(
            ".x,.y{box-sizing:border-box;position:absolute}",
            r#"export function A() {
                return <span className="x" />;
            }"#,
            "span",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::BoxSizing) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "border-box")
            }
            other => panic!("expected box sizing before another declaration, got {other:?}"),
        }
    }

    #[test]
    fn tailwind_spacing_calc_resolves_a_logical_side() {
        let el = apply_built(
            ":root{--spacing:.25rem}.x{right:calc(var(--spacing) * 2.5)}",
            r#"export function A() {
                return <svg className="x" />;
            }"#,
            "svg",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::Right) {
            Some(dui_core::source_model::StyleValue::Length { value, unit }) => {
                assert_eq!(value, 0.625);
                assert_eq!(unit, dui_core::source_model::LengthUnit::Rem);
            }
            other => panic!("expected calc right offset, got {other:?}"),
        }
    }

    #[test]
    fn built_background_clip_is_a_standalone_stylesheet_declaration() {
        let el = apply_built(
            ".bg-clip-padding{background-clip:padding-box}",
            r#"export function A() {
                return <button className="bg-clip-padding" />;
            }"#,
            "button",
            Some("bg-clip-padding"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::BackgroundClip) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "padding-box")
            }
            other => panic!("expected background-clip padding-box, got {other:?}"),
        }
    }

    #[test]
    fn built_word_break_is_independent_of_overflow_wrap() {
        use dui_core::source_model::{StyleProperty as P, StyleValue as V};
        let el = apply_built(
            ".label{word-break:BREAK-ALL;overflow-wrap:normal}",
            r#"export function A() { return <span className="label" />; }"#,
            "span",
            Some("label"),
        );
        for (property, expected) in [(P::WordBreak, "break-all"), (P::OverflowWrap, "normal")] {
            assert!(
                matches!(length_declaration(&el, property), Some(V::Keyword { value }) if value == expected)
            );
        }
    }

    #[test]
    fn built_appearance_none_is_a_stylesheet_declaration() {
        let el = apply_built(
            ".appearance-none{appearance:none}",
            r#"export function A() {
                return <select className="appearance-none" />;
            }"#,
            "select",
            Some("appearance-none"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::Appearance) {
            Some(dui_core::source_model::StyleValue::Keyword { value }) => {
                assert_eq!(value, "none")
            }
            other => panic!("expected appearance:none, got {other:?}"),
        }
    }

    #[test]
    fn tailwind_translate_calc_becomes_a_translate_transform() {
        let el = apply_built(
            ".x{--tw-translate-y:calc(calc(1 / 2 * 100%) * -1);translate:0 var(--tw-translate-y)}",
            r#"export function A() {
                return <svg className="x" />;
            }"#,
            "svg",
            Some("x"),
        );
        match length_declaration(&el, dui_core::source_model::StyleProperty::Transform) {
            Some(dui_core::source_model::StyleValue::Transforms { operations }) => {
                let [dui_core::source_model::TransformOperation::Translate(translate)] =
                    operations.as_slice()
                else {
                    panic!("expected one translate operation, got {operations:?}")
                };
                assert_eq!(translate.translate.x.value, 0.0);
                assert_eq!(translate.translate.y.value, -50.0);
                assert_eq!(
                    translate.translate.y.unit,
                    dui_core::source_model::LengthUnit::Percent
                );
            }
            other => panic!("expected translate transform, got {other:?}"),
        }
    }
}
