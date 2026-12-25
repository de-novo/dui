//! Presentation attributes: SVG attributes and the HTML `align` attribute as CSS declarations.

use super::element_tree::{ElementRecord, ElementTree};
use super::inline_evidence::{literal, scalar_text};
use super::property_names::{inherited_property_css, model_properties_for_css_property};
use super::report::FONT_WEIGHT_CSS_PROPERTY;
use crate::cascade::{html_hints, mathml_hints};
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn html_boolean_attribute(name: &str) -> bool {
    matches!(
        name,
        "allowfullscreen"
            | "async"
            | "autofocus"
            | "autoplay"
            | "checked"
            | "controls"
            | "default"
            | "defer"
            | "disabled"
            | "formnovalidate"
            | "hidden"
            | "inert"
            | "ismap"
            | "itemscope"
            | "loop"
            | "multiple"
            | "muted"
            | "nomodule"
            | "novalidate"
            | "open"
            | "playsinline"
            | "readonly"
            | "required"
            | "reversed"
            | "selected"
    )
}

pub(super) fn react_attr_value(attr: &str, expr: &sm::Expr) -> Option<Option<String>> {
    if matches!(expr, sm::Expr::Undefined) {
        return Some(None);
    }
    match literal(expr) {
        Some(Value::Null) => Some(None),
        Some(Value::Bool(false)) if html_boolean_attribute(attr) => Some(None),
        Some(Value::Bool(false)) => Some(Some("false".into())),
        Some(Value::Bool(true)) if !html_boolean_attribute(attr) => Some(Some("true".into())),
        Some(value) => scalar_text(value).map(Some),
        None => None,
    }
}

pub(super) fn dom_attr_name(name: &str) -> Option<String> {
    if name == "children"
        || name == "key"
        || name == "ref"
        || name == "style"
        || name.starts_with("on")
        || name.starts_with("...")
    {
        return None;
    }
    let name = match name {
        "className" | "class" => "class",
        "htmlFor" => "for",
        // Execution retains the exact DOM attribute separately from the
        // parsed style object. Only the former is evidence for selectors.
        "data-dui-execution-inline-style" => "style",
        other => other,
    };
    Some(name.to_ascii_lowercase())
}

fn svg_attribute_token(name: &str) -> String {
    name.chars()
        .filter(|character| *character != '-')
        .collect::<String>()
        .to_ascii_lowercase()
}

pub(super) fn svg_presentation_attribute_name(name: &str) -> Option<&'static str> {
    let token = svg_attribute_token(name);
    Some(match token.as_str() {
        "alignmentbaseline" => "alignment-baseline",
        "baselineshift" => "baseline-shift",
        "clip" => "clip",
        "clippath" => "clip-path",
        "cliprule" => "clip-rule",
        "color" => "color",
        "colorinterpolation" => "color-interpolation",
        "colorinterpolationfilters" => "color-interpolation-filters",
        "colorprofile" => "color-profile",
        "colorrendering" => "color-rendering",
        "cursor" => "cursor",
        "cx" => "cx",
        "cy" => "cy",
        "d" => "d",
        "direction" => "direction",
        "display" => "display",
        "dominantbaseline" => "dominant-baseline",
        "enablebackground" => "enable-background",
        "fill" => "fill",
        "fillopacity" => "fill-opacity",
        "fillrule" => "fill-rule",
        "filter" => "filter",
        "floodcolor" => "flood-color",
        "floodopacity" => "flood-opacity",
        "fontfamily" => "font-family",
        "fontsize" => "font-size",
        "fontsizeadjust" => "font-size-adjust",
        "fontstretch" => "font-stretch",
        "fontstyle" => "font-style",
        "fontvariant" => "font-variant",
        "fontweight" => "font-weight",
        "glyphorientationhorizontal" => "glyph-orientation-horizontal",
        "glyphorientationvertical" => "glyph-orientation-vertical",
        "gradienttransform" => "transform",
        "height" => "height",
        "imagerendering" => "image-rendering",
        "kerning" => "kerning",
        "letterspacing" => "letter-spacing",
        "lightingcolor" => "lighting-color",
        "markerend" => "marker-end",
        "markermid" => "marker-mid",
        "markerstart" => "marker-start",
        "mask" => "mask",
        "masktype" => "mask-type",
        "opacity" => "opacity",
        "overflow" => "overflow",
        "paintorder" => "paint-order",
        "pathlength" => "path-length",
        "patterntransform" => "transform",
        "pointerevents" => "pointer-events",
        "r" => "r",
        "rx" => "rx",
        "ry" => "ry",
        "shaperendering" => "shape-rendering",
        "stopcolor" => "stop-color",
        "stopopacity" => "stop-opacity",
        "stroke" => "stroke",
        "strokedasharray" => "stroke-dasharray",
        "strokedashoffset" => "stroke-dashoffset",
        "strokelinecap" => "stroke-linecap",
        "strokelinejoin" => "stroke-linejoin",
        "strokemiterlimit" => "stroke-miterlimit",
        "strokeopacity" => "stroke-opacity",
        "strokewidth" => "stroke-width",
        "textanchor" => "text-anchor",
        "textdecoration" => "text-decoration",
        "textoverflow" => "text-overflow",
        "textrendering" => "text-rendering",
        "transform" => "transform",
        "transformorigin" => "transform-origin",
        "unicodebidi" => "unicode-bidi",
        "vectoreffect" => "vector-effect",
        "visibility" => "visibility",
        "whitespace" => "white-space",
        "width" => "width",
        "wordspacing" => "word-spacing",
        "writingmode" => "writing-mode",
        "x" => "x",
        "y" => "y",
        _ => return None,
    })
}

/// Whether an attribute of a page's SVG element looks like a presentation attribute but is not
/// one. React writes `strokeWidth` in its source as `stroke-width`; in a document the first name
/// means nothing. Only names with a hyphen differ that way: `gradientTransform` and
/// `pathLength` are the names of the SVG standard.
pub fn is_misspelled_svg_presentation_attribute(name: &str) -> bool {
    svg_presentation_attribute_name(name).is_some_and(|property| {
        property.contains('-') && property != "path-length" && name != property
    })
}

pub(super) fn svg_presentation_attribute_applies(tag: &str, attr: &str, property: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    let token = svg_attribute_token(attr);
    match property {
        "cx" | "cy" => matches!(tag.as_str(), "circle" | "ellipse"),
        "r" => tag == "circle",
        "rx" | "ry" => matches!(tag.as_str(), "ellipse" | "rect"),
        "d" => tag == "path",
        "width" | "height" | "x" | "y" => {
            matches!(tag.as_str(), "foreignobject" | "image" | "rect" | "svg")
        }
        "transform" => match token.as_str() {
            "transform" => !matches!(
                tag.as_str(),
                "lineargradient" | "pattern" | "radialgradient"
            ),
            "gradienttransform" => matches!(tag.as_str(), "lineargradient" | "radialgradient"),
            "patterntransform" => tag == "pattern",
            _ => false,
        },
        "fill" => !matches!(
            tag.as_str(),
            "animate" | "animatemotion" | "animatetransform" | "discard" | "set"
        ),
        _ => true,
    }
}

fn presentation_longhands(css_property: &str) -> Vec<&str> {
    match css_property {
        "overflow" => vec!["overflow-x", "overflow-y"],
        "text-decoration" => vec![
            "text-decoration-line",
            "text-decoration-style",
            "text-decoration-color",
            "text-decoration-thickness",
        ],
        other => vec![other],
    }
}

fn presentation_unresolved(text: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: text.into(),
        reason: "Cannot type SVG presentation attribute value".into(),
        refinement: None,
    }
}

fn presentation_value_supported(css_property: &str, value: &sm::StyleValue) -> bool {
    if matches!(value, sm::StyleValue::Unresolved { .. }) {
        return true;
    }
    if let sm::StyleValue::Keyword { value } = value {
        if matches!(
            value.as_str(),
            "inherit" | "initial" | "revert" | "revert-layer" | "unset"
        ) {
            return true;
        }
        if css_property == FONT_WEIGHT_CSS_PROPERTY
            && matches!(value.as_str(), "normal" | "bold" | "bolder" | "lighter")
        {
            return true;
        }
    }
    let properties = model_properties_for_css_property(css_property);
    !properties.is_empty()
        && properties
            .iter()
            .any(|property| accepts_style_value(*property, value))
}

fn finish_presentation_declaration(declaration: &mut sm::BuiltCssDeclaration, raw: &str) {
    for longhand in &mut declaration.longhands {
        if let sm::StyleValue::Number { value } = longhand.value {
            let properties = model_properties_for_css_property(&longhand.css_property);
            let number = sm::StyleValue::Number { value };
            let length = sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            };
            let number_supported = properties
                .iter()
                .any(|property| accepts_style_value(*property, &number));
            let length_supported = properties
                .iter()
                .any(|property| accepts_style_value(*property, &length));
            if !number_supported && length_supported {
                longhand.value = length;
            }
        }
        if !presentation_value_supported(&longhand.css_property, &longhand.value) {
            longhand.value = presentation_unresolved(raw);
        }
    }
}

fn presentation_style_source(
    element: &ElementRecord,
    property: &str,
    raw: &str,
) -> sm::StyleSource {
    sm::StyleSource {
        syntax: sm::StyleSyntax::Inline,
        text: format!("{property}:{raw};"),
        location: element.location.clone().unwrap_or(sm::Location {
            file: String::new(),
            line: 0,
            column: 0,
            start: 0,
            end: 0,
        }),
    }
}

fn presentation_declaration(
    element: &ElementRecord,
    property: &str,
    raw: Option<&str>,
) -> sm::BuiltCssDeclaration {
    let text = raw.unwrap_or("");
    let from = presentation_style_source(element, property, text);
    if let Some(raw) = raw {
        // The transform presentation attribute keeps the backward-compatible SVG grammar
        // in which unitless numbers are user units; the CSS value parser would reject
        // them, so type it before the generic declaration expansion (SVG 2 §8.4.2).
        if property == "transform"
            && let Some(value) = dui_css::value::svg_transform_attribute_value(raw)
        {
            return sm::BuiltCssDeclaration {
                css_property: property.into(),
                important: false,
                longhands: vec![sm::BuiltCssLonghand {
                    css_property: property.into(),
                    value,
                }],
                omitted_longhand_resets: Vec::new(),
                from,
            };
        }
        // The attribute takes unitless numbers as user units, as `transform` does; Chrome
        // draws `transform-origin="100 50"` around (100, 50).
        let value = if property == "transform-origin" {
            raw.split_whitespace()
                .map(|token| {
                    if token.parse::<f64>().is_ok_and(f64::is_finite) {
                        format!("{token}px")
                    } else {
                        token.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            raw.to_owned()
        };
        let mut declaration = dui_css::cascade::expand_declaration(property, &value, false, from);
        finish_presentation_declaration(&mut declaration, raw);
        declaration
    } else {
        sm::BuiltCssDeclaration {
            css_property: property.into(),
            important: false,
            longhands: presentation_longhands(property)
                .into_iter()
                .map(|longhand| sm::BuiltCssLonghand {
                    css_property: longhand.into(),
                    value: sm::StyleValue::Unresolved {
                        text: String::new(),
                        reason: "SVG presentation attribute value is unproven".into(),
                        refinement: None,
                    },
                })
                .collect(),
            omitted_longhand_resets: Vec::new(),
            from,
        }
    }
}

fn svg_presentation_attribute_values(
    element: &ElementRecord,
) -> BTreeMap<&'static str, Option<&str>> {
    let mut properties = BTreeMap::<&'static str, Option<&str>>::new();
    if !element.namespace.is_svg() || element.opaque_component {
        return properties;
    }
    for (attr, raw) in &element.attrs {
        if let Some(property) = svg_presentation_attribute_name(attr)
            && svg_presentation_attribute_applies(&element.tag, attr, property)
            // An invalid value is no declaration at all, so the next one applies. The
            // attribute grammar is not the one of the CSS property (Transforms 1 §8).
            && match property {
                "transform" => dui_css::value::svg_transform_attribute_value(raw).is_some(),
                "width" | "height" => !dui_css::value::invalid_svg_size_attribute(raw),
                _ => true,
            }
        {
            properties.insert(property, Some(raw.as_str()));
        }
    }
    for attr in &element.unknown_attrs {
        if let Some(property) = svg_presentation_attribute_name(attr)
            && svg_presentation_attribute_applies(&element.tag, attr, property)
        {
            properties.entry(property).or_insert(None);
        }
    }
    properties
}

pub(super) const HTML_ALIGN_ATTRIBUTE: &str = "align";

const HTML_ALIGN_UNRESOLVED_REASON: &str = "Cannot type the HTML align presentational hint value";

/// The HTML `align` presentational hint (HTML Standard 15.3.3 and 15.3.8) as the
/// `text-align` value it maps to, measured on the Chromium baseline (2026-12-08):
/// block containers and table sections and cells map left, right, center and middle to
/// the block-aligning `-webkit-*` keywords; other HTML elements take the keyword itself,
/// with middle as center; form controls, replaced elements, table, hr and caption
/// ignore it. `None` means the element has no hint for this attribute; the flag marks the
/// block-aligning values.
fn html_align_text_align(tag: &str, raw: &str) -> Option<(String, bool)> {
    let tag = tag.to_ascii_lowercase();
    if matches!(
        tag.as_str(),
        "button"
            | "caption"
            | "embed"
            | "hr"
            | "iframe"
            | "img"
            | "input"
            | "object"
            | "select"
            | "table"
            | "textarea"
    ) {
        return None;
    }
    let value = raw.trim().to_ascii_lowercase();
    let block = matches!(
        tag.as_str(),
        "div" | "p" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    );
    Some(match (block, value.as_str()) {
        (true, "left") => ("-webkit-left".to_owned(), true),
        (true, "right") => ("-webkit-right".to_owned(), true),
        (true, "center" | "middle") => ("-webkit-center".to_owned(), true),
        (false, "middle") => ("center".to_owned(), false),
        _ => (value, false),
    })
}

/// An HTML element's presentational hints, as one author-origin rule of specificity zero.
/// A known `align` value becomes its `text-align`; an attribute whose value is unknown is
/// an unresolved winner; an attribute that may be absent adds nothing, like SVG
/// presentation attributes.
pub(super) fn html_presentation_rule(
    elements: &[ElementRecord],
    at: usize,
) -> Option<sm::BuiltCssRule> {
    let element = &elements[at];
    if element.namespace.is_svg() || element.opaque_component {
        return None;
    }
    let hints = if element.namespace.is_mathml() {
        mathml_hints::declarations(element)
    } else {
        html_hints::declarations(elements, at)
    };
    let mut declarations: Vec<_> = hints
        .into_iter()
        .map(|(property, value)| presentation_declaration(element, property, Some(&value)))
        .collect();
    declarations.extend(html_align_declaration(element));
    if declarations.is_empty() {
        return None;
    }
    // A document element that no source writes has no place of its own, so the first written
    // element stands for the document it is in.
    let written = |element: &ElementRecord| {
        let location = element.location.as_ref();
        location
            .filter(|location| !location.file.is_empty())
            .cloned()
    };
    if written(element).is_none()
        && let Some(location) = elements.iter().find_map(written)
    {
        for declaration in &mut declarations {
            declaration.from.location = location.clone();
        }
    }
    Some(sm::BuiltCssRule {
        id: "html:presentational-hints".into(),
        selector: String::new(),
        selector_ast: sm::CssSelectorAst::default(),
        specificity: [0, 0, 0],
        layer: None,
        source_order: 0,
        important: false,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: Vec::new(),
        declarations,
    })
}

fn html_align_declaration(element: &ElementRecord) -> Option<sm::BuiltCssDeclaration> {
    let css_property = inherited_property_css(sm::StyleProperty::TextAlign)?;
    let declaration = if let Some(raw) = element.attrs.get(HTML_ALIGN_ATTRIBUTE) {
        let (value, block_aligning) = html_align_text_align(&element.tag, raw)?;
        let mut declaration = presentation_declaration(element, css_property, Some(&value));
        for longhand in &mut declaration.longhands {
            if !block_aligning
                && let sm::StyleValue::Unresolved { reason, .. } = &mut longhand.value
            {
                *reason = HTML_ALIGN_UNRESOLVED_REASON.into();
            }
        }
        declaration
    } else if element.unknown_attrs.contains(HTML_ALIGN_ATTRIBUTE) {
        html_align_text_align(&element.tag, "")?;
        let mut declaration = presentation_declaration(element, css_property, None);
        for longhand in &mut declaration.longhands {
            longhand.value = sm::StyleValue::Unresolved {
                text: String::new(),
                reason: "HTML align presentational hint value is unproven".into(),
                refinement: None,
            };
        }
        declaration
    } else {
        return None;
    };
    Some(declaration)
}

/// Every presentational hint input of one element, for cascade decision caching.
pub(super) fn presentation_attribute_signature(
    element: &ElementRecord,
) -> BTreeMap<String, Option<String>> {
    let mut signature: BTreeMap<String, Option<String>> =
        svg_presentation_attribute_values(element)
            .into_iter()
            .map(|(property, value)| (property.to_owned(), value.map(str::to_owned)))
            .collect();
    if !element.namespace.is_svg() && !element.opaque_component {
        // Some hints come from the attributes of the table around a cell.
        let hints = element.presentation_rule.iter();
        for declaration in hints.flat_map(|rule| &rule.declarations) {
            signature.insert(
                format!("css:{}", declaration.css_property),
                Some(declaration.from.text.clone()),
            );
        }
        if let Some(raw) = element.attrs.get(HTML_ALIGN_ATTRIBUTE) {
            signature.insert(
                HTML_ALIGN_ATTRIBUTE.to_owned(),
                html_align_text_align(&element.tag, raw).map(|(value, _)| value),
            );
        } else if element.unknown_attrs.contains(HTML_ALIGN_ATTRIBUTE) {
            signature.insert(HTML_ALIGN_ATTRIBUTE.to_owned(), None);
        }
    }
    signature
}

pub(super) fn svg_presentation_rule(element: &ElementRecord) -> Option<sm::BuiltCssRule> {
    let properties = svg_presentation_attribute_values(element);
    if properties.is_empty() {
        return None;
    }
    let declarations = properties
        .into_iter()
        .map(|(property, raw)| presentation_declaration(element, property, raw))
        .collect();
    Some(sm::BuiltCssRule {
        id: "svg:presentation-attributes".into(),
        selector: String::new(),
        selector_ast: sm::CssSelectorAst::default(),
        specificity: [0, 0, 0],
        layer: None,
        source_order: 0,
        important: false,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: Vec::new(),
        declarations,
    })
}

pub(super) fn presentation_properties(element: &ElementRecord) -> BTreeSet<sm::StyleProperty> {
    let mut out = BTreeSet::new();
    if element.opaque_component {
        return out;
    }
    if !element.namespace.is_svg() {
        if (element.attrs.contains_key(HTML_ALIGN_ATTRIBUTE)
            || element.unknown_attrs.contains(HTML_ALIGN_ATTRIBUTE))
            && html_align_text_align(&element.tag, "").is_some()
        {
            out.insert(sm::StyleProperty::TextAlign);
        }
        let hints = element.presentation_rule.iter();
        for declaration in hints.flat_map(|rule| &rule.declarations) {
            for longhand in &declaration.longhands {
                out.extend(model_properties_for_css_property(&longhand.css_property));
            }
        }
        return out;
    }
    let attrs = element.attrs.keys().chain(element.unknown_attrs.iter());
    for attr in attrs {
        let Some(property) = svg_presentation_attribute_name(attr) else {
            continue;
        };
        if !svg_presentation_attribute_applies(&element.tag, attr, property) {
            continue;
        }
        for longhand in presentation_longhands(property) {
            out.extend(model_properties_for_css_property(longhand));
        }
    }
    out
}

pub(super) fn tree_presentation_properties(tree: &ElementTree) -> BTreeSet<sm::StyleProperty> {
    tree.elements
        .iter()
        .flat_map(presentation_properties)
        .collect()
}
