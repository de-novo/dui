//! Owns typing the value one declaration gives a property.

mod background;
mod border;
mod grid;
mod shadow;
mod spacing;

use super::{
    super::{
        P, V, alignment_shorthand, gap_shorthand, grid_tracks, grow_factor, length, modules,
        shorthand, size_value, transform_origin, translate_value,
    },
    rules::{CustomVars, Rule},
    sheet::Sheet,
};
use crate::validation::takes_style_value;
use dui_core::source_model as m;
use dui_css::css_wide::{Meaning, css_wide_keyword, initial_value, meaning};
use dui_css::evaluation::{
    font_family_value, font_size_token, length_operand, model_length, parse_box_shadow,
    parse_font_shorthand, resolve_embedded_vars, text_shadow,
};
use dui_css::properties::{alpha_mix, edge_properties, flex_basis};
use std::borrow::Cow;

/// One declaration as it is read for one property.
struct Declared<'d> {
    property: P,
    name: &'d str,
    raw: &'d str,
    vars: &'d CustomVars<'d>,
}

impl Declared<'_> {
    fn keyword(&self, allowed: &[&str]) -> Option<V> {
        allowed.contains(&self.raw).then(|| V::Keyword {
            value: self.raw.into(),
        })
    }

    /// `word`, or the value of the custom property it refers to.
    fn word<'w>(&'w self, word: &'w str) -> Option<&'w str> {
        match word
            .strip_prefix("var(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            Some(name) => self.vars.get(name.trim()).copied().flatten(),
            None => Some(word),
        }
    }
}

fn substituted<'r>(raw: &'r str, vars: &CustomVars<'_>) -> Option<Cow<'r, str>> {
    if raw.contains("var(") {
        resolve_embedded_vars(raw, vars, 0).map(Cow::Owned)
    } else {
        Some(Cow::Borrowed(raw))
    }
}

/// The keywords of properties that take nothing else.
fn keywords(property: P) -> Option<&'static [&'static str]> {
    Some(match property {
        P::BoxSizing => &["content-box", "border-box"],
        P::Display => &[
            "grid",
            "flex",
            "inline-flex",
            "inline-block",
            "block",
            "inline",
            "none",
        ],
        P::OverflowX => &["visible", "auto", "scroll", "hidden", "clip"],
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
        _ => return None,
    })
}

/// Properties whose length may need custom properties, `calc()` or viewport units.
fn takes_length(property: P) -> bool {
    matches!(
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
    )
}

impl<'a> Sheet<'a> {
    /// The value a declaration gives the property. One that the model has no field for stays
    /// unresolved, with its reason.
    pub(super) fn value(&self, property: P, rule: &Rule<'_>, vars: &CustomVars<'_>) -> Option<V> {
        let keyword = substituted(rule.value, vars).and_then(|raw| css_wide_keyword(&raw));
        let value = match keyword {
            Some(keyword) => self.css_wide_value(property, rule, keyword),
            None => self.declared_value(property, rule, vars)?,
        };
        Some(if takes_style_value(property, &value) {
            value
        } else {
            rule.unresolved("The model has no value for this CSS value", None)
        })
    }

    /// A CSS-wide keyword as the property's definition reads it: the initial value takes the
    /// same way as one that the sheet writes out.
    fn css_wide_value(&self, property: P, rule: &Rule<'_>, keyword: &str) -> V {
        let name = dui_css::css_property(property).unwrap_or(rule.name);
        match meaning(name, keyword) {
            Ok(Meaning::Inherit) => V::Keyword {
                value: "inherit".into(),
            },
            Ok(Meaning::Initial(raw)) => {
                let vars = CustomVars::new();
                self.substituted_value(&Declared {
                    property,
                    name,
                    raw,
                    vars: &vars,
                })
                .filter(|value| {
                    !matches!(value, V::Unresolved { refinement: None, .. })
                        && takes_style_value(property, value)
                })
                .or_else(|| initial_value(property, name, raw))
                .unwrap_or_else(|| {
                    let reason = format!(
                        "CSS-wide keyword {keyword} resolves to the spec initial value `{raw}` for `{name}`, which the model has no value for"
                    );
                    rule.unresolved(&reason, None)
                })
            }
            Err(reason) => rule.unresolved(&reason, None),
        }
    }

    fn declared_value(&self, property: P, rule: &Rule<'_>, vars: &CustomVars<'_>) -> Option<V> {
        match (rule.name, property) {
            (name, P::FontFamily) if name != "font" => {
                return font_family_value(rule.value, vars);
            }
            ("background", P::FillLayers) => {
                return background::shorthand_layers(&substituted(rule.value, vars)?);
            }
            (
                "background-image"
                | "background-size"
                | "background-position"
                | "background-repeat"
                | "background-origin"
                | "background-clip",
                P::FillLayers,
            ) => {
                let context = rule.fill_context.as_deref().unwrap_or(rule.value);
                return background::context_layers(&substituted(context, vars)?);
            }
            (_, P::FillLayers) => return None,
            ("box-shadow", P::BoxShadow) => {
                return parse_box_shadow(rule.value, vars).map(|value| V::Keyword { value });
            }
            _ => {}
        }
        let raw = substituted(rule.value, vars)?;
        let declared = Declared {
            property,
            name: rule.name,
            raw: &raw,
            vars,
        };
        self.substituted_value(&declared)
    }

    fn substituted_value(&self, declared: &Declared<'_>) -> Option<V> {
        let raw = declared.raw;
        match (declared.name, declared.property) {
            (_, P::TextShadow) => text_shadow(raw),
            ("background-clip", P::BackgroundClip) => {
                declared.keyword(&["border-box", "padding-box", "content-box", "text"])
            }
            ("background", P::BackgroundClip) => background::shorthand_clip(raw),
            (_, P::BackgroundClip) => None,
            ("font", _) => font_part(declared),
            ("position", _) => {
                declared.keyword(&["static", "relative", "absolute", "fixed", "sticky"])
            }
            ("translate", P::Transform) => {
                translate_value(raw, |part| length_operand(part, declared.vars))
            }
            ("z-index", _) => declared.keyword(&["auto"]).or_else(|| {
                let value = raw.parse::<i32>().ok()?.into();
                Some(V::Number { value })
            }),
            (_, P::Top | P::Right | P::Bottom | P::Left) => spacing::inset(declared),
            (
                _,
                P::BorderTopLeftRadius
                | P::BorderTopRightRadius
                | P::BorderBottomRightRadius
                | P::BorderBottomLeftRadius,
            ) => spacing::corner_radius(declared),
            ("background-image", _) => background::dot(declared),
            ("background-size", _) => background::tile_size(declared),
            ("box-shadow", _) => shadow::part(declared),
            ("padding-block" | "margin-block", _) if self.horizontal_block => {
                spacing::block_side(declared)
            }
            ("flex", _) => spacing::flex_part(declared),
            (_, P::Shrink) => grow_factor(raw),
            (_, P::FlexBasis) => flex_basis(raw),
            (_, P::RowGap | P::ColumnGap) if !raw.starts_with("calc(") => {
                spacing::gap_axis(declared)
            }
            ("transform-origin", P::TransformOriginX) => transform_origin(raw).map(|(x, _)| x),
            ("transform-origin", P::TransformOriginY) => transform_origin(raw).map(|(_, y)| y),
            ("grid-template" | "grid", _) => grid::shorthand_part(declared),
            (name, P::GridTemplateAreas) if name != "grid-template-areas" => None,
            (_, P::GridTemplateAreas | P::GridAutoFlow | P::GridAutoColumns | P::GridAutoRows) => {
                dui_css::declaration(declared.name, raw).map(|(_, value)| value)
            }
            ("grid-template-columns", P::GridTemplateColumns | P::GridColumnMinimum) => {
                grid::template_columns(declared)
            }
            (_, P::GridTemplateColumns | P::GridTemplateRows) => grid_tracks(raw),
            (_, P::GridColumnStart | P::GridColumnEnd | P::GridRowStart | P::GridRowEnd) => {
                grid::line(declared)
            }
            (_, P::GridColumnMinimum) => None,
            ("flex-flow", _) => flex_flow_part(declared),
            (_, P::BackdropBlur) => backdrop_filter(raw),
            (_, P::Background | P::Color) if raw.starts_with("color-mix(") => {
                alpha_mix(raw, declared.vars)
            }
            (_, P::WordBreak) => {
                let value = dui_css::typed_value("word-break", raw);
                m::accepts_style_value(P::WordBreak, &value).then_some(value)
            }
            (_, property) if keywords(property).is_some() => declared.keyword(keywords(property)?),
            (name, _) if edge_properties(name).is_some() => border::part(declared),
            _ => general_value(declared),
        }
    }
}

/// A blur alone is its radius, and more filters are a list.
fn backdrop_filter(raw: &str) -> Option<V> {
    if let Some(operations) = dui_css::filter::backdrop(raw) {
        return Some(V::Filters { operations });
    }
    size_value(
        P::BorderWidth,
        raw.strip_prefix("blur(")?.strip_suffix(')')?,
    )
}

fn font_part(declared: &Declared<'_>) -> Option<V> {
    let font = parse_font_shorthand(declared.raw)?;
    match declared.property {
        P::FontSize => length(font.size).or_else(|| {
            font_size_token(font.size).then(|| V::Keyword {
                value: font.size.into(),
            })
        }),
        P::LineHeight => model_length(declared.property, font.line_height?, declared.vars),
        P::FontFamily => Some(V::Keyword {
            value: font.family.into(),
        }),
        P::FontWeight => {
            let value = match font.weight.unwrap_or("normal") {
                "normal" => 400.0,
                "bold" => 700.0,
                numeric => numeric.parse::<f64>().ok()?,
            };
            Some(V::Number { value })
        }
        _ => None,
    }
}

fn flex_flow_part(declared: &Declared<'_>) -> Option<V> {
    let (direction, wrap) = dui_css::value::flex_flow(declared.raw)?;
    let (name, value) = if declared.property == P::Direction {
        ("flex-direction", direction.unwrap_or("row"))
    } else {
        ("flex-wrap", wrap.unwrap_or("nowrap"))
    };
    modules::declaration(name, value).map(|(_, value)| value)
}

/// Declarations without a rule of their own: shared shorthands, lengths, then the CSS Modules
/// reading of the longhand.
fn general_value(declared: &Declared<'_>) -> Option<V> {
    let (property, raw) = (declared.property, declared.raw);
    let name = match declared.name {
        "grid-gap" => "gap",
        "background" => "background-color",
        name => name,
    };
    if property == P::BorderRadius && name != "border-radius" {
        return None;
    }
    if let Some(parts) = alignment_shorthand(name, raw)
        .or_else(|| gap_shorthand(name, raw))
        .or_else(|| shorthand(name, raw))
    {
        return parts
            .into_iter()
            .find(|(part, _)| *part == property)
            .map(|(_, value)| value);
    }
    if takes_length(property)
        && let Some(value) = model_length(property, raw, declared.vars)
    {
        return Some(value);
    }
    if name == "gap" && raw.starts_with("calc(") {
        return spacing::scaled_gap(declared);
    }
    let (properties, value) = modules::declaration(name, raw)?;
    properties.contains(&property).then_some(value)
}

pub(super) fn final_typed_value(value: V) -> Option<Box<V>> {
    (!matches!(value, V::Token { .. } | V::Unresolved { .. })).then_some(Box::new(value))
}

#[cfg(test)]
mod tests {
    use super::{P, V, takes_style_value};
    use crate::style::built::test_support::{apply_built, length_declaration};

    #[test]
    fn css_wide_keywords_give_every_property_a_value_of_the_model() {
        let table: serde_json::Value =
            serde_json::from_str(dui_css::property_values::CSS_PROPERTY_VALUES_JSON)
                .expect("property values");
        let names = table["properties"].as_object().expect("properties");
        let mut rejected = Vec::new();
        for name in names.keys() {
            for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
                let el = apply_built(
                    &format!(".x{{{name}:{keyword}}}"),
                    r#"export function A() { return <div className="x" />; }"#,
                    "div",
                    Some("x"),
                );
                for declaration in &el.style {
                    if !takes_style_value(declaration.property, &declaration.value) {
                        rejected.push((declaration.property, keyword));
                    }
                }
            }
        }
        assert!(rejected.is_empty(), "{rejected:?}");
    }

    #[test]
    fn css_wide_keywords_take_the_definition_of_the_property() {
        let read = |css: &str, property| {
            let el = apply_built(
                &format!(".x{{{css}}}"),
                r#"export function A() { return <div className="x" />; }"#,
                "div",
                Some("x"),
            );
            length_declaration(&el, property).expect(css)
        };
        let keyword = |value: &str| V::Keyword {
            value: value.into(),
        };
        for (css, property, expected) in [
            (
                "scrollbar-width:initial",
                P::ScrollbarWidth,
                keyword("auto"),
            ),
            ("scrollbar-width:unset", P::ScrollbarWidth, keyword("auto")),
            (
                "scrollbar-color:INITIAL",
                P::ScrollbarColor,
                keyword("auto"),
            ),
            (
                "scrollbar-color:unset",
                P::ScrollbarColor,
                keyword("inherit"),
            ),
            ("text-align:initial", P::TextAlign, keyword("start")),
            ("overflow-wrap:unset", P::OverflowWrap, keyword("inherit")),
            (
                "font-weight:initial",
                P::FontWeight,
                V::Number { value: 400.0 },
            ),
        ] {
            assert_eq!(read(css, property), expected, "{css}");
        }
        for css in ["scrollbar-width:revert", "scrollbar-width:revert-layer"] {
            assert!(
                matches!(read(css, P::ScrollbarWidth), V::Unresolved { reason, .. } if reason.contains("does not state")),
                "{css}"
            );
        }
    }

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
