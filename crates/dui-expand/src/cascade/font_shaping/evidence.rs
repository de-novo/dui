//! Font declarations written in `style` attributes.

use crate::cascade::element_tree::ElementTree;
use crate::cascade::inline_evidence::inline_declaration_text_property;
use crate::cascade::substituted_value::normalize_font_family_list;
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::cascade) fn inline_font_or_color_value(
    css: &str,
    raw: &str,
) -> Option<sm::StyleValue> {
    let text = raw.trim();
    match css {
        "color" | "background-color" => dui_css::value::color(text),
        "font-family" => {
            normalize_font_family_list(text).map(|value| sm::StyleValue::Keyword { value })
        }
        "font-weight" if text.eq_ignore_ascii_case("normal") => {
            Some(sm::StyleValue::Number { value: 400.0 })
        }
        "font-weight" if text.eq_ignore_ascii_case("bold") => {
            Some(sm::StyleValue::Number { value: 700.0 })
        }
        "font-weight" => dui_css::declaration(css, text)
            .map(|(_, value)| value)
            .filter(|value| matches!(value, sm::StyleValue::Number { .. })),
        _ => None,
    }
}

/// After the cascade pipeline, compete element-attached (inline) declarations against
/// important rule-table winners. Per CSS Cascade 5 §6.1, inline normal declarations lose
/// to author important rules, and inline important declarations lose only to user-agent
/// important rules. When a rule-table winner outranks the inline declaration, the winner
/// is appended after it so render order (last wins) produces the correct computed value.
/// A losing inline grid projection must be removed when the winner uses
/// the other representation. Consumers would otherwise see both forms.
#[allow(clippy::too_many_arguments)]
pub(super) const FONT_SHAPING_INPUT_PROPERTIES: [&str; 12] = [
    "font-feature-settings",
    "font-kerning",
    "font-variant-ligatures",
    "font-variant-position",
    "font-variant-caps",
    "font-variant-numeric",
    "font-variant-alternates",
    "font-variant-east-asian",
    "font-variant-emoji",
    "font-variation-settings",
    "font-optical-sizing",
    "font-width",
];

pub(super) fn normalize_font_input_key(raw: &str) -> Option<String> {
    let mut key = raw.trim();
    if key.len() >= 2
        && matches!(key.chars().next(), Some('"' | '\''))
        && key.ends_with(key.chars().next().expect("nonempty key"))
    {
        key = &key[1..key.len() - 1];
    }
    if key.is_empty() || key.chars().any(char::is_whitespace) {
        return None;
    }
    let mut out = String::new();
    for character in key.chars() {
        if character.is_ascii_uppercase() {
            out.push('-');
            out.push(character.to_ascii_lowercase());
        } else if character.is_ascii_alphanumeric() || character == '-' {
            out.push(character.to_ascii_lowercase());
        }
    }
    if out == "font-stretch" {
        out = "font-width".into();
    }
    Some(out)
}

fn font_input_key_relevant(key: &str) -> bool {
    key == "all"
        || key == "font"
        || key == "font-variant"
        || FONT_SHAPING_INPUT_PROPERTIES.contains(&key)
}

#[derive(Clone, Debug)]
pub(in crate::cascade) struct FontInlineDeclarationEvidence {
    pub(in crate::cascade) css_property: String,
    pub(super) raw_value: String,
    pub(in crate::cascade) important: bool,
    pub(in crate::cascade) order: usize,
    pub(super) invalid_reason: Option<String>,
    pub(in crate::cascade) from: sm::StyleSource,
}

#[derive(Clone, Debug, Default)]
pub(in crate::cascade) struct FontInlineEvidence {
    pub(in crate::cascade) declarations: Vec<FontInlineDeclarationEvidence>,
    pub(in crate::cascade) open: bool,
}

fn font_style_attribute_declarations(
    text: &str,
    location: &sm::Location,
) -> Vec<FontInlineDeclarationEvidence> {
    let mut out = Vec::new();
    for (order, declaration) in dui_css::split_declarations(text).into_iter().enumerate() {
        let Some((name, raw_value)) = declaration.split_once(':') else {
            continue;
        };
        let Some(css_property) = normalize_font_input_key(name) else {
            continue;
        };
        if !font_input_key_relevant(&css_property) {
            continue;
        }
        let (raw_value, importance) =
            dui_css::syntax::split_declaration_importance(raw_value.trim());
        out.push(FontInlineDeclarationEvidence {
            css_property,
            raw_value: raw_value.trim().into(),
            important: importance == Some(true),
            order,
            invalid_reason: (importance.is_none())
                .then(|| "Malformed CSS declaration importance".to_owned()),
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: declaration.into(),
                location: location.clone(),
            },
        });
    }
    out
}

fn strip_js_string_literal(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.len() < 2 {
        return None;
    }
    if raw.starts_with('"') && raw.ends_with('"') {
        return serde_json::from_str::<String>(raw).ok();
    }
    if raw.starts_with('\'') && raw.ends_with('\'') {
        let inner = &raw[1..raw.len() - 1];
        let mut out = String::new();
        let mut escaped = false;
        for character in inner.chars() {
            if escaped {
                out.push(match character {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    other => other,
                });
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else {
                out.push(character);
            }
        }
        return (!escaped).then_some(out);
    }
    None
}

/// The key and value of one inline declaration: CSS text (`font-stretch: condensed;`) or a
/// style object entry (`fontStretch: "condensed",`).
fn font_pair_key_value(text: &str) -> Option<(String, String)> {
    let (key, raw) = text.split_once(':')?;
    let key = normalize_font_input_key(key)?;
    let raw = inline_value_text(raw);
    let value = strip_js_string_literal(raw).unwrap_or_else(|| raw.to_owned());
    Some((key, value))
}

/// The value of an inline declaration without the separator after it.
fn inline_value_text(raw: &str) -> &str {
    raw.trim().trim_end_matches([',', ';']).trim()
}

fn remember_font_inline_declaration(
    evidence: &mut FontInlineEvidence,
    seen: &mut BTreeSet<(String, String, bool)>,
    mut declaration: FontInlineDeclarationEvidence,
) {
    // The text of a declaration in a `style` attribute ends with its semicolon.
    if let Some(value) = declaration.raw_value.trim_end().strip_suffix(';') {
        declaration.raw_value = value.trim_end().to_owned();
    }
    let key = (
        declaration.css_property.clone(),
        declaration.raw_value.clone(),
        declaration.important,
    );
    if seen.insert(key) {
        evidence.declarations.push(declaration);
    }
}

/// Whether element-attached inline style evidence can hide a font shaping input.
/// Entries already attributed to a typed or textually parseable non-font property
/// cannot: they are evidence about their own property only, exactly like the
/// ordinary longhand pipeline treats them. Genuine openness remains when the JSX
/// style value is not enumerable or an inline entry cannot be attributed to any
/// property at all.
fn font_inline_evidence_open(element: &sm::Element) -> bool {
    if let Some(expr) = element.props.get("style") {
        match expr {
            sm::Expr::Undefined => {}
            sm::Expr::Literal {
                value: Value::Null | Value::String(_) | Value::Object(_),
            } => {}
            sm::Expr::Object { .. } => {}
            _ => return true,
        }
    }
    for (css_property, text) in element
        .unmodeled_style
        .iter()
        .filter(|style| style.syntax == sm::StyleSyntax::Inline)
        .map(|style| (Some(style.css_property.as_str()), style.text.as_str()))
        .chain(
            element
                .unresolved_style
                .iter()
                .filter(|style| style.syntax == sm::StyleSyntax::Inline)
                .map(|style| (style.css_property.as_deref(), style.text.as_str())),
        )
    {
        if css_property.is_some() || inline_declaration_text_property(text).is_some() {
            continue;
        }
        return true;
    }
    false
}

pub(in crate::cascade) fn collect_font_inline_evidence(
    root: &sm::Node,
    tree: &ElementTree,
) -> BTreeMap<usize, FontInlineEvidence> {
    let mut out = BTreeMap::<usize, FontInlineEvidence>::new();
    let mut seen = BTreeMap::<usize, BTreeSet<(String, String, bool)>>::new();
    // Synthetic document shell elements of a component model are outside the
    // extracted surface. Exactly like their inherited ordinary properties, their
    // element-attached style is treated as absent unless extraction recorded it.
    // The captured style attribute is exact at capture time for every element,
    // exactly like the ordinary longhand pipeline reads it: attribute openness is
    // a selector-matching and mutation-settling fact, not proof that the captured
    // declarations are incomplete. Only the unclosed-capture flavor, where the
    // style attribute content itself was never recorded, keeps the input open.
    for (index, record) in tree.elements.iter().enumerate() {
        let mut evidence = FontInlineEvidence {
            declarations: Vec::new(),
            open: record.unknown_attrs.contains("style"),
        };
        if let Some(style) = record.attrs.get("style")
            && let Some(location) = &record.location
        {
            for declaration in font_style_attribute_declarations(style, location) {
                remember_font_inline_declaration(
                    &mut evidence,
                    seen.entry(index).or_default(),
                    declaration,
                );
            }
        }
        if evidence.open || !evidence.declarations.is_empty() {
            out.insert(index, evidence);
        }
    }

    fn visit(
        node: &sm::Node,
        tree: &ElementTree,
        out: &mut BTreeMap<usize, FontInlineEvidence>,
        seen: &mut BTreeMap<usize, BTreeSet<(String, String, bool)>>,
    ) {
        if let sm::Node::Element(element) = node
            && let Some(index) = tree.by_id.get(&element.id).copied()
        {
            let evidence = out.entry(index).or_default();
            evidence.open |= font_inline_evidence_open(element);
            let mut order = evidence
                .declarations
                .iter()
                .map(|declaration| declaration.order)
                .max()
                .map(|order| order + 1)
                .unwrap_or(0);
            let mut seen_pairs = BTreeSet::new();
            for declaration in &element.style {
                if declaration.from.syntax != sm::StyleSyntax::Inline
                    || !matches!(
                        declaration.property,
                        sm::StyleProperty::FontFeatures | sm::StyleProperty::FontVariationAxes
                    )
                    || !seen_pairs.insert(declaration.from.text.clone())
                {
                    continue;
                }
                let Some((key, mut raw_value)) = font_pair_key_value(&declaration.from.text) else {
                    continue;
                };
                if !font_input_key_relevant(&key) {
                    continue;
                }
                let mut invalid_reason = None;
                if let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value {
                    if reason == dui_css::FONT_SHAPING_PENDING_REASON {
                        raw_value = text.clone();
                    }
                    if reason == dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON {
                        invalid_reason = Some(reason.clone());
                    }
                }
                remember_font_inline_declaration(
                    evidence,
                    seen.entry(index).or_default(),
                    FontInlineDeclarationEvidence {
                        css_property: key,
                        raw_value,
                        important: declaration.important == Some(true),
                        order,
                        invalid_reason,
                        from: declaration.from.clone(),
                    },
                );
                order += 1;
            }
            for style in element
                .unmodeled_style
                .iter()
                .map(|style| {
                    (
                        Some(style.css_property.as_str()),
                        style.text.as_str(),
                        style.syntax,
                        &style.location,
                    )
                })
                .chain(element.unresolved_style.iter().map(|style| {
                    (
                        style.css_property.as_deref(),
                        style.text.as_str(),
                        style.syntax,
                        &style.location,
                    )
                }))
            {
                let (css_property, text, syntax, location) = style;
                if syntax != sm::StyleSyntax::Inline {
                    continue;
                }
                let parsed = css_property
                    .and_then(normalize_font_input_key)
                    .and_then(|key| {
                        text.split_once(':').map(|(_, raw)| {
                            let (raw, importance) = dui_css::syntax::split_declaration_importance(
                                inline_value_text(raw),
                            );
                            (
                                key,
                                raw.trim().to_owned(),
                                importance == Some(true),
                                importance.is_none(),
                            )
                        })
                    })
                    .or_else(|| {
                        let (key, raw) = font_pair_key_value(text)?;
                        let (raw, importance) =
                            dui_css::syntax::split_declaration_importance(raw.trim());
                        Some((
                            key,
                            raw.trim().to_owned(),
                            importance == Some(true),
                            importance.is_none(),
                        ))
                    });
                let Some((key, raw_value, important, malformed)) = parsed else {
                    continue;
                };
                if !font_input_key_relevant(&key) {
                    continue;
                }
                remember_font_inline_declaration(
                    evidence,
                    seen.entry(index).or_default(),
                    FontInlineDeclarationEvidence {
                        css_property: key,
                        raw_value,
                        important,
                        order,
                        invalid_reason: malformed
                            .then(|| "Malformed CSS declaration importance".to_owned()),
                        from: sm::StyleSource {
                            syntax: sm::StyleSyntax::Inline,
                            text: text.into(),
                            location: location.clone(),
                        },
                    },
                );
                order += 1;
            }
        }
        for child in node.children() {
            visit(child, tree, out, seen);
        }
    }
    visit(root, tree, &mut out, &mut seen);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inline_declaration_gives_its_value_without_the_separator() {
        // HTML style attributes keep the `;`, style objects the `,`. Chrome 161 draws
        // `style="font-stretch: condensed;"` at 75%. `font-stretch` is the legacy name of
        // `font-width`.
        for text in ["font-stretch: condensed;", "fontStretch: \"condensed\","] {
            let (key, value) = font_pair_key_value(text).expect(text);
            assert_eq!(
                (key.as_str(), value.as_str()),
                ("font-width", "condensed"),
                "{text}"
            );
        }
        let (_, value) = font_pair_key_value("font-variation-settings: 'wght' 650;").expect("axes");
        assert_eq!(value, "'wght' 650");
    }
}
