//! Map static style syntax and retain the source of each unsupported declaration.
pub(crate) mod built;
pub(crate) mod cascade;
pub(crate) mod directives;
pub(crate) mod document;
pub(crate) mod modules;
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

pub(crate) use dui_css::fill;
pub(crate) use dui_css::value::{
    alignment_shorthand, color, export_value, flex_keyword, gap_shorthand, grid_area_lines,
    grid_line_pair, grid_line_value, grid_tracks, grow_factor, length, letter_spacing, line_height,
    nonnegative_length, shorthand, size_property, size_value, spacing, spacing_value,
    transform_origin, translate_value, uniform_gap, unresolved_alignment,
};

pub fn theme(f: &File) -> Vec<m::Token> {
    let mut tokens = BTreeMap::new();
    let mut pending = vec![f.tree.root_node()];
    let mut nodes = Vec::new();
    while let Some(node) = pending.pop() {
        nodes.push(node);
        pending.extend(children(node));
    }
    for decl in nodes.into_iter().filter(|n| n.kind() == "declaration") {
        let parts = children(decl);
        let [name, value, rest @ ..] = parts.as_slice() else {
            continue;
        };
        let name = f.text(*name);
        if !name.starts_with("--") {
            continue;
        }
        let val = &f.src[value.start_byte()..rest.last().unwrap_or(value).end_byte()];
        let group = if name.starts_with("--color-") || color(val).is_some() {
            m::TokenGroup::Color
        } else if name == "--spacing" || name.starts_with("--spacing-") {
            m::TokenGroup::Spacing
        } else if name.starts_with("--radius") {
            m::TokenGroup::Radius
        } else {
            continue;
        };
        let parsed = if group == m::TokenGroup::Color {
            color(val)
        } else if group == m::TokenGroup::Spacing && val.parse::<f64>().ok() == Some(0.) {
            Some(V::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            })
        } else {
            length(val)
        };
        let value = parsed
            .map(|value| export_value(value, val))
            .unwrap_or_else(|| V::Unresolved {
                text: val.into(),
                reason: "Unsupported theme value".into(),
                refinement: None,
            });
        tokens.insert(
            name.to_owned(),
            m::Token {
                id: format!("{}#{name}", f.path),
                name: name.into(),
                group,
                value,
                modes: Default::default(),
                syntax: m::StyleSyntax::Theme,
                location: Some(f.loc(decl)),
                package: None,
            },
        );
    }
    resolve_aliases(&mut tokens);
    tokens.into_values().collect()
}
// Resolve only single-argument var() references inside one parsed custom-property stylesheet.
// Cache the terminal value, but keep the immediate target ID for consumers editing tokens.
fn resolve_aliases(tokens: &mut BTreeMap<String, m::Token>) {
    let mut links = BTreeMap::new();
    for (name, token) in tokens.iter() {
        let V::Unresolved { text, .. } = &token.value else {
            continue;
        };
        let Some(target) = text
            .strip_prefix("var(")
            .and_then(|s| s.strip_suffix(')'))
            .map(str::trim)
        else {
            continue;
        };
        if let Some(other) = tokens.get(target)
            && other.group == token.group
        {
            links.insert(name.clone(), target.to_owned());
        }
    }
    let mut resolved: BTreeMap<String, Option<V>> = BTreeMap::new();
    for start in links.keys() {
        let mut seen = BTreeSet::new();
        let mut current = start;
        let terminal = loop {
            if let Some(cached) = resolved.get(current) {
                break cached.clone();
            }
            let Some(next) = links.get(current) else {
                break tokens.get(current).and_then(|t| match &t.value {
                    v @ (V::Color { .. }
                    | V::Length { .. }
                    | V::Clamp { .. }
                    | V::LengthExpression { .. }) => Some(v.clone()),
                    V::Number { .. }
                    | V::Keyword { .. }
                    | V::Tracks { .. }
                    | V::GridAreas { .. }
                    | V::GridLine { .. }
                    | V::Transforms { .. }
                    | V::FillLayers { .. }
                    | V::Filters { .. }
                    | V::Image { .. }
                    | V::ClipShape { .. }
                    | V::ScrollbarColor { .. }
                    | V::FontFeatures { .. }
                    | V::FontVariationAxes { .. }
                    | V::DashPattern { .. }
                    | V::NineSlice { .. }
                    | V::ImageSlice { .. }
                    | V::Reflection { .. }
                    | V::TextShadows { .. }
                    | V::BorderSpacing { .. }
                    | V::Position { .. }
                    | V::Token { .. }
                    | V::Unresolved { .. } => None,
                });
            };
            if !seen.insert(current.clone()) {
                break None;
            }
            current = next;
        };
        for name in seen {
            resolved.insert(name, terminal.clone());
        }
    }
    for (name, target) in links {
        if let Some(Some(value)) = resolved.remove(&name) {
            let id = tokens[&target].id.clone();
            if let Some(token) = tokens.get_mut(&name) {
                token.value = V::Token {
                    token: id,
                    resolved: Some(Box::new(value)),
                };
            }
        }
    }
}
fn css_property_name(name: &str) -> String {
    let mut css_name = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            css_name.push('-');
            css_name.push(c.to_ascii_lowercase());
        } else {
            css_name.push(c);
        }
    }
    css_name
}
fn inline(f: &File, pair: Ast<'_>, value_text: Option<&str>) -> Option<(Vec<P>, V)> {
    let name = f.name(pair, "key")?;
    let raw = field(pair, "value")?;
    if name == "flexGrow" {
        let source = f.text(raw);
        let value = match unwrap_expr(raw).kind() {
            "string" => value_text.and_then(grow_factor),
            "number" | "unary_expression" => grow_factor(f.text(unwrap_expr(raw))),
            _ => None,
        }
        .unwrap_or_else(|| V::Unresolved {
            text: source.into(),
            reason: "Expected a nonnegative flex grow factor".into(),
            refinement: None,
        });
        return Some((vec![P::Grow], value));
    }
    // React spells standard CSS properties in camelCase and numeric lengths in logical pixels.
    let css_name = css_property_name(name);
    if let Some(props) = spacing(&css_name) {
        let value = match crate::symbols::literal(f, raw) {
            Some(serde_json::Value::String(_)) => spacing_value(&css_name, value_text?)?,
            _ if matches!(raw.kind(), "number" | "unary_expression") => {
                let n = f.text(raw).parse::<f64>().ok().filter(|v| v.is_finite())?;
                if css_name.starts_with("padding") && n < 0. {
                    return None;
                }
                V::Length {
                    value: n,
                    unit: m::LengthUnit::Px,
                }
            }
            _ => return None,
        };
        return Some((props.to_vec(), value));
    }
    let literal = crate::symbols::literal(f, raw);
    if let Some(property) = size_property(&css_name) {
        let value = literal
            .as_ref()
            .and_then(|v| {
                if let Some(n) = v.as_f64().filter(|n| *n >= 0.) {
                    Some(V::Length {
                        value: n,
                        unit: m::LengthUnit::Px,
                    })
                } else if v.is_string() {
                    size_value(property, value_text?)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| V::Unresolved {
                text: f.text(raw).into(),
                reason: "Unsupported size value".into(),
                refinement: None,
            });
        return Some((vec![property], value));
    }
    if let Some(parts) = alignment_shorthand(&css_name, value_text.unwrap_or("")) {
        return Some((parts.iter().map(|(p, _)| *p).collect(), {
            let first = parts[0].1.clone();
            if parts.iter().all(|(_, value)| *value == first) {
                first
            } else {
                unresolved_alignment(f.text(raw))
            }
        }));
    }
    if let Some(mapped) = flex_keyword(&css_name, value_text, f.text(raw)) {
        return Some(mapped);
    }
    if matches!(name, "letterSpacing" | "wordSpacing") {
        let word = name == "wordSpacing";
        let expr = unwrap_expr(raw);
        let value = match expr.kind() {
            "number" | "unary_expression" => f
                .text(expr)
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map(|value| V::Length {
                    value,
                    unit: m::LengthUnit::Px,
                }),
            _ if word => value_text.and_then(dui_css::value::word_spacing),
            _ => value_text.and_then(letter_spacing),
        }
        .unwrap_or_else(|| V::Unresolved {
            text: f.text(raw).into(),
            reason: if word {
                "Unsupported word spacing"
            } else {
                "Unsupported letter spacing"
            }
            .into(),
            refinement: None,
        });
        return Some((
            vec![if word {
                P::WordSpacing
            } else {
                P::LetterSpacing
            }],
            value,
        ));
    }
    if name == "lineHeight" {
        let value =
            line_height(value_text.unwrap_or(f.text(raw))).unwrap_or_else(|| V::Unresolved {
                text: f.text(raw).into(),
                reason: "Unsupported line height".into(),
                refinement: None,
            });
        return Some((vec![P::LineHeight], value));
    }
    if css_name == "text-shadow" {
        let value = value_text
            .and_then(dui_css::evaluation::text_shadow)
            .unwrap_or_else(|| V::Unresolved {
                text: f.text(raw).into(),
                reason: "Unsupported or unresolved text shadow".into(),
                refinement: None,
            });
        return Some((vec![P::TextShadow], value));
    }
    // The model stores one canonical `boxShadow` list. `typed_value` is the same
    // grammar as built CSS: `[inset ]Xpx Ypx [blur [spread]] #hex`, layers joined
    // by `", "`. A missing color, `currentcolor`, or a font- or viewport-relative
    // length stays unresolved instead of dropping a layer or keeping `rgb()`.
    if css_name == "box-shadow" {
        let raw = value_text?;
        return Some((
            vec![P::BoxShadow],
            dui_css::cascade::typed_value("box-shadow", raw),
        ));
    }
    if let Some(properties) = dui_css::font_shaping_inline_properties(&css_name) {
        return Some((
            properties,
            V::Unresolved {
                text: value_text.unwrap_or_else(|| f.text(raw)).into(),
                reason: dui_css::FONT_SHAPING_PENDING_REASON.into(),
                refinement: None,
            },
        ));
    }
    let val = literal?;
    let props = match name {
        "gap" => {
            let value = if let Some(n) = val.as_f64().filter(|n| *n >= 0.) {
                V::Length {
                    value: n,
                    unit: m::LengthUnit::Px,
                }
            } else {
                uniform_gap(value_text?)?
            };
            return Some((vec![P::Gap], value));
        }
        "borderRadius" => vec![P::BorderRadius],
        "fontSize" => vec![P::FontSize],
        "color" | "backgroundColor" => {
            return Some((
                vec![if name == "color" {
                    P::Color
                } else {
                    P::Background
                }],
                color(value_text?)?,
            ));
        }
        "order" => {
            let n = val
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .or_else(|| value_text?.trim().parse::<i32>().ok())?;
            return Some((
                vec![P::Order],
                V::Number {
                    value: f64::from(n),
                },
            ));
        }
        "fontWeight" | "opacity" => {
            return Some((
                vec![if name == "opacity" {
                    P::Opacity
                } else {
                    P::FontWeight
                }],
                V::Number {
                    value: val.as_f64()?,
                },
            ));
        }
        "visibility" => {
            return dui_css::declaration("visibility", value_text?);
        }
        "columnCount" => {
            if let Some(n) = val
                .as_f64()
                .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0)
            {
                return Some((vec![P::ColumnCount], V::Number { value: n }));
            }
            return dui_css::declaration("column-count", value_text?);
        }
        "columnWidth" => {
            if let Some(n) = val.as_f64().filter(|n| n.is_finite() && *n >= 0.0) {
                return Some((
                    vec![P::ColumnWidth],
                    V::Length {
                        value: n,
                        unit: m::LengthUnit::Px,
                    },
                ));
            }
            return dui_css::declaration("column-width", value_text?);
        }
        "columnFill" => {
            return dui_css::declaration("column-fill", value_text?);
        }
        "columnSpan" => {
            return dui_css::declaration("column-span", value_text?);
        }
        "breakInside" => {
            return dui_css::declaration("break-inside", value_text?);
        }
        "tabSize" => {
            if let Some(n) = val.as_f64().filter(|n| n.is_finite() && *n >= 0.0) {
                return Some((vec![P::TabSize], V::Number { value: n }));
            }
            return dui_css::declaration("tab-size", value_text?);
        }
        _ => return None,
    };
    let value = if let Some(n) = val.as_f64() {
        V::Length {
            value: n,
            unit: m::LengthUnit::Px,
        }
    } else {
        length(value_text?)?
    };
    Some((props, value))
}
/// Lower one class or inline-style value when its source syntax is already known.
/// JSX attributes call this through `attribute`; package render rules use the same
/// value-level mapping so a delegated intrinsic element does not silently lose style evidence.
pub(crate) fn value_attribute(
    f: &File,
    class: bool,
    value: Option<Ast<'_>>,
    source_text: &str,
    source_location: m::Location,
    stylesheet_needs_build: bool,
    element: &mut m::Element,
) {
    let syntax = if class {
        m::StyleSyntax::Class
    } else {
        m::StyleSyntax::Inline
    };
    let unresolved_reason = if class && stylesheet_needs_build {
        crate::css_source::NEEDS_BUILD_REASON
    } else {
        "Unsupported style syntax"
    };
    let mut record = |text: &str,
                      location: m::Location,
                      mapped: Option<(Vec<P>, V)>,
                      importance: Option<bool>| {
        if let Some((props, value)) = mapped {
            for property in props {
                element.style.push(m::StyleDeclaration {
                    important: importance,
                    property,
                    value: export_value(value.clone(), text),
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: m::StyleSource {
                        syntax,
                        text: text.into(),
                        location: location.clone(),
                    },
                })
            }
        } else {
            element.unresolved_style.push(m::UnresolvedStyle {
                css_property: None,
                syntax,
                text: text.into(),
                reason: unresolved_reason.into(),
                location,
            })
        }
    };
    if let Some(value) = value {
        if class && value.kind() == "string" {
            let quoted = f.text(value);
            let mut at = 1;
            for word in quoted[1..quoted.len() - 1].split_whitespace() {
                let offset = at + quoted[at..].find(word).unwrap_or(0);
                let mut loc = f.loc(value);
                let before = &quoted[..offset];
                let lines = before.matches('\n').count() as u32;
                if let Some((_, last)) = before.rsplit_once('\n') {
                    loc.line += lines;
                    loc.column = 1 + last.chars().count() as u32
                } else {
                    loc.column += before.chars().count() as u32
                }
                loc.start += offset as u32;
                loc.end = loc.start + word.len() as u32;
                record(word, loc, None, None);
                at = offset + word.len();
            }
            return;
        }
        if !class && first(value).is_some() && unwrap_expr(value).kind() == "object" {
            for pair in children(unwrap_expr(value)) {
                let literal = field(pair, "value").and_then(|raw| crate::symbols::literal(f, raw));
                let (value_text, importance) = match literal.as_ref() {
                    Some(serde_json::Value::String(text)) => {
                        let (stripped, importance) =
                            dui_css::syntax::split_declaration_importance(text);
                        (Some(stripped), importance)
                    }
                    Some(_) => (None, Some(false)),
                    None => (None, None),
                };
                let expanded = f
                    .name(pair, "key")
                    .and_then(|name| shorthand(&css_property_name(name), value_text?));
                if importance == Some(true) {
                    // A style object is script data handed to a UI runtime, not CSS
                    // text: the `!important` suffix is not declaration syntax here.
                    let properties = expanded
                        .map(|sides| sides.into_iter().map(|(property, _)| property).collect())
                        .or_else(|| inline(f, pair, value_text).map(|(properties, _)| properties));
                    let unresolved = V::Unresolved {
                        text: f.text(pair).into(),
                        reason: dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON.into(),
                        refinement: None,
                    };
                    record(
                        f.text(pair),
                        f.loc(pair),
                        properties.map(|properties| (properties, unresolved)),
                        None,
                    );
                    continue;
                }
                if let Some(sides) = expanded {
                    for (property, value) in sides {
                        record(
                            f.text(pair),
                            f.loc(pair),
                            Some((vec![property], value)),
                            importance,
                        )
                    }
                } else {
                    record(
                        f.text(pair),
                        f.loc(pair),
                        inline(f, pair, value_text),
                        importance,
                    )
                }
            }
            return;
        }
    }
    record(source_text, source_location, None, None)
}

pub fn attribute(f: &File, attr: Ast<'_>, stylesheet_needs_build: bool, element: &mut m::Element) {
    let parts = children(attr);
    let class = parts.first().is_some_and(|n| f.text(*n) == "className");
    value_attribute(
        f,
        class,
        parts.get(1).copied(),
        f.text(attr),
        f.loc(attr),
        stylesheet_needs_build,
        element,
    );
}
