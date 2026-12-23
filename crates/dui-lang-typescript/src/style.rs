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
/// One `name: value` pair of a style object. React spells standard CSS properties in camelCase
/// and numeric lengths in logical pixels.
struct InlinePair<'a> {
    file: &'a File,
    name: &'a str,
    css_name: String,
    raw: Ast<'a>,
    /// The text of a string value without its importance.
    text: Option<&'a str>,
}

fn px(value: f64) -> V {
    V::Length {
        value,
        unit: m::LengthUnit::Px,
    }
}

impl<'a> InlinePair<'a> {
    fn source(&self) -> &'a str {
        self.file.text(self.raw)
    }

    fn literal(&self) -> Option<serde_json::Value> {
        crate::symbols::literal(self.file, self.raw)
    }

    fn unresolved(&self, reason: &str) -> V {
        V::Unresolved {
            text: self.source().into(),
            reason: reason.into(),
            refinement: None,
        }
    }

    fn flex_grow(&self) -> V {
        let value = unwrap_expr(self.raw);
        match value.kind() {
            "string" => self.text.and_then(grow_factor),
            "number" | "unary_expression" => grow_factor(self.file.text(value)),
            _ => None,
        }
        .unwrap_or_else(|| self.unresolved("Expected a nonnegative flex grow factor"))
    }

    fn spacing(&self) -> Option<V> {
        if let Some(serde_json::Value::String(_)) = self.literal() {
            return spacing_value(&self.css_name, self.text?);
        }
        if !matches!(self.raw.kind(), "number" | "unary_expression") {
            return None;
        }
        let value = self.source().parse::<f64>().ok()?;
        let allowed = value.is_finite() && (value >= 0. || !self.css_name.starts_with("padding"));
        allowed.then(|| px(value))
    }

    fn size(&self, property: P) -> V {
        self.literal()
            .and_then(|value| match value.as_f64().filter(|n| *n >= 0.) {
                Some(value) => Some(px(value)),
                None if value.is_string() => size_value(property, self.text?),
                None => None,
            })
            .unwrap_or_else(|| self.unresolved("Unsupported size value"))
    }

    fn letter_or_word_spacing(&self, property: P) -> V {
        let value = unwrap_expr(self.raw);
        let word = property == P::WordSpacing;
        match value.kind() {
            "number" | "unary_expression" => {
                let number = self.file.text(value).parse::<f64>().ok();
                number.filter(|n| n.is_finite()).map(px)
            }
            _ if word => self.text.and_then(dui_css::value::word_spacing),
            _ => self.text.and_then(letter_spacing),
        }
        .unwrap_or_else(|| {
            self.unresolved(if word {
                "Unsupported word spacing"
            } else {
                "Unsupported letter spacing"
            })
        })
    }

    /// The properties whose value has to be a literal.
    fn literal_value(&self) -> Option<(Vec<P>, V)> {
        let literal = self.literal()?;
        let number = literal.as_f64();
        let nonnegative = number.filter(|n| *n >= 0.);
        let (property, value) = match self.name {
            "gap" => (
                P::Gap,
                match nonnegative {
                    Some(value) => px(value),
                    None => uniform_gap(self.text?)?,
                },
            ),
            "borderRadius" | "fontSize" => (
                if self.name == "fontSize" {
                    P::FontSize
                } else {
                    P::BorderRadius
                },
                match number {
                    Some(value) => px(value),
                    None => length(self.text?)?,
                },
            ),
            "color" => (P::Color, color(self.text?)?),
            "backgroundColor" => (P::Background, color(self.text?)?),
            "order" => {
                let order = literal
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .or_else(|| self.text?.trim().parse::<i32>().ok())?;
                (
                    P::Order,
                    V::Number {
                        value: f64::from(order),
                    },
                )
            }
            "fontWeight" => (P::FontWeight, V::Number { value: number? }),
            "opacity" => (P::Opacity, V::Number { value: number? }),
            "visibility" | "columnFill" | "columnSpan" | "breakInside" | "columnCount"
            | "columnWidth" | "tabSize" => match (self.name, nonnegative) {
                ("columnCount", Some(value)) if value >= 1. && value.fract() == 0. => {
                    (P::ColumnCount, V::Number { value })
                }
                ("columnWidth", Some(value)) => (P::ColumnWidth, px(value)),
                ("tabSize", Some(value)) => (P::TabSize, V::Number { value }),
                _ => return dui_css::declaration(&self.css_name, self.text?),
            },
            _ => return None,
        };
        Some((vec![property], value))
    }
}

fn inline(f: &File, pair: Ast<'_>, value_text: Option<&str>) -> Option<(Vec<P>, V)> {
    let name = f.name(pair, "key")?;
    let pair = InlinePair {
        file: f,
        name,
        css_name: css_property_name(name),
        raw: field(pair, "value")?,
        text: value_text,
    };
    if name == "flexGrow" {
        return Some((vec![P::Grow], pair.flex_grow()));
    }
    let css_name = pair.css_name.as_str();
    if let Some(properties) = spacing(css_name) {
        return Some((properties.to_vec(), pair.spacing()?));
    }
    if let Some(property) = size_property(css_name) {
        return Some((vec![property], pair.size(property)));
    }
    if let Some(parts) = alignment_shorthand(css_name, value_text.unwrap_or("")) {
        let first = parts[0].1.clone();
        let value = if parts.iter().all(|(_, value)| *value == first) {
            first
        } else {
            unresolved_alignment(pair.source())
        };
        return Some((parts.iter().map(|(property, _)| *property).collect(), value));
    }
    if let Some(mapped) = flex_keyword(css_name, value_text, pair.source()) {
        return Some(mapped);
    }
    let (property, value) = match name {
        "letterSpacing" => (
            P::LetterSpacing,
            pair.letter_or_word_spacing(P::LetterSpacing),
        ),
        "wordSpacing" => (P::WordSpacing, pair.letter_or_word_spacing(P::WordSpacing)),
        "lineHeight" => (
            P::LineHeight,
            line_height(value_text.unwrap_or(pair.source()))
                .unwrap_or_else(|| pair.unresolved("Unsupported line height")),
        ),
        "textShadow" | "text-shadow" => (
            P::TextShadow,
            value_text
                .and_then(dui_css::evaluation::text_shadow)
                .unwrap_or_else(|| pair.unresolved("Unsupported or unresolved text shadow")),
        ),
        // The model stores one canonical `boxShadow` list. `typed_value` is the same
        // grammar as built CSS: `[inset ]Xpx Ypx [blur [spread]] #hex`, layers joined
        // by `", "`. A missing color, `currentcolor`, or a font- or viewport-relative
        // length stays unresolved instead of dropping a layer or keeping `rgb()`.
        "boxShadow" | "box-shadow" => (
            P::BoxShadow,
            dui_css::cascade::typed_value("box-shadow", value_text?),
        ),
        _ => {
            let Some(properties) = dui_css::font_shaping_inline_properties(css_name) else {
                return pair.literal_value();
            };
            let value = V::Unresolved {
                text: value_text.unwrap_or(pair.source()).into(),
                reason: dui_css::FONT_SHAPING_PENDING_REASON.into(),
                refinement: None,
            };
            return Some((properties, value));
        }
    };
    Some((vec![property], value))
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
    let mut recorder = StyleRecorder {
        syntax: if class {
            m::StyleSyntax::Class
        } else {
            m::StyleSyntax::Inline
        },
        unresolved_reason: if class && stylesheet_needs_build {
            crate::css_source::NEEDS_BUILD_REASON
        } else {
            "Unsupported style syntax"
        },
        element,
    };
    match value {
        Some(value) if class && value.kind() == "string" => {
            recorder.class_words(f, value);
        }
        Some(value)
            if !class && first(value).is_some() && unwrap_expr(value).kind() == "object" =>
        {
            for pair in children(unwrap_expr(value)) {
                recorder.style_pair(f, pair);
            }
        }
        _ => recorder.unresolved(source_text, source_location),
    }
}

/// Adds the declarations of one style attribute to an element.
struct StyleRecorder<'a> {
    syntax: m::StyleSyntax,
    unresolved_reason: &'static str,
    element: &'a mut m::Element,
}

impl StyleRecorder<'_> {
    fn unresolved(&mut self, text: &str, location: m::Location) {
        self.element.unresolved_style.push(m::UnresolvedStyle {
            css_property: None,
            syntax: self.syntax,
            text: text.into(),
            reason: self.unresolved_reason.into(),
            location,
        });
    }

    /// Classes get their values from the built stylesheet, so every word stays unresolved here.
    fn class_words(&mut self, f: &File, value: Ast<'_>) {
        let quoted = f.text(value);
        let mut at = 1;
        for word in quoted[1..quoted.len() - 1].split_whitespace() {
            let offset = at + quoted[at..].find(word).unwrap_or(0);
            let mut loc = f.loc(value);
            let before = &quoted[..offset];
            if let Some((_, last)) = before.rsplit_once('\n') {
                loc.line += before.matches('\n').count() as u32;
                loc.column = 1 + last.chars().count() as u32
            } else {
                loc.column += before.chars().count() as u32
            }
            loc.start += offset as u32;
            loc.end = loc.start + word.len() as u32;
            self.unresolved(word, loc);
            at = offset + word.len();
        }
    }

    fn style_pair(&mut self, f: &File, pair: Ast<'_>) {
        let literal = field(pair, "value").and_then(|raw| crate::symbols::literal(f, raw));
        let (value_text, importance) = match literal.as_ref() {
            Some(serde_json::Value::String(text)) => {
                let (stripped, importance) = dui_css::syntax::split_declaration_importance(text);
                (Some(stripped), importance)
            }
            Some(_) => (None, Some(false)),
            None => (None, None),
        };
        let expanded = f
            .name(pair, "key")
            .and_then(|name| shorthand(&css_property_name(name), value_text?));
        let declarations: Option<Vec<(P, V)>> = expanded.or_else(|| {
            let (properties, value) = inline(f, pair, value_text)?;
            Some(properties.into_iter().map(|p| (p, value.clone())).collect())
        });
        let Some(declarations) = declarations else {
            self.unresolved(f.text(pair), f.loc(pair));
            return;
        };
        for (property, value) in declarations {
            if importance == Some(true) {
                // A style object is script data handed to a UI runtime, not CSS
                // text: the `!important` suffix is not declaration syntax here.
                let value = V::Unresolved {
                    text: f.text(pair).into(),
                    reason: dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON.into(),
                    refinement: None,
                };
                self.declaration(f, pair, property, value, None);
            } else {
                self.declaration(f, pair, property, value, importance);
            }
        }
    }

    fn declaration(
        &mut self,
        f: &File,
        pair: Ast<'_>,
        property: P,
        value: V,
        important: Option<bool>,
    ) {
        let text = f.text(pair);
        self.element.style.push(m::StyleDeclaration {
            important,
            property,
            value: export_value(value, text),
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: m::StyleSource {
                syntax: self.syntax,
                text: text.into(),
                location: f.loc(pair),
            },
        });
    }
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
