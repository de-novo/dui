//! Decides whether list markers can change the box of their item.

use super::{
    context::Context,
    elements::horizontal_axis,
    preformatted_text::direct_first_line_baseline,
    rects::{EPSILON, finite},
    style_values::{apply_css_wide_keyword, final_declaration, keyword_final_value},
    unmodeled_values::{declaration_value_text, selector_has_marker_subject},
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use serde_json::Value;

#[derive(Clone, Debug)]
struct ListStyleValues {
    type_: Option<String>,
    image: Option<String>,
}

impl ListStyleValues {
    fn initial() -> Self {
        Self {
            type_: Some("disc".to_owned()),
            image: Some("none".to_owned()),
        }
    }

    fn proven(&self) -> bool {
        self.type_.is_some() && self.image.is_some()
    }

    fn has_marker_contents(&self) -> bool {
        self.image.as_deref().is_some_and(|value| value != "none")
            || self.type_.as_deref().is_some_and(|value| value != "none")
    }

    fn no_marker_contents_proven(&self) -> bool {
        self.proven() && !self.has_marker_contents()
    }
}

// Each cascade winner keeps its source declaration. A shorthand may have
// lost one longhand to a later rule. Only take the winning component here.
fn apply_list_declaration(values: &mut ListStyleValues, property: &str, raw: &str) -> bool {
    let value = declaration_value_text(raw);
    if value.is_empty() {
        return false;
    }
    let shorthand = property == "list-style"
        || raw
            .split_once(':')
            .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case("list-style"));
    let keyword = value.to_ascii_lowercase();
    let wide = matches!(
        keyword.as_str(),
        "initial" | "inherit" | "unset" | "revert" | "revert-layer"
    );
    let parts = if shorthand && !wide {
        let Some(parts) = dui_css::cascade::parse_list_style(value) else {
            return false;
        };
        Some(parts)
    } else {
        None
    };
    for (name, initial, target) in [
        ("list-style-image", "none", &mut values.image),
        ("list-style-type", "disc", &mut values.type_),
    ] {
        if property != "list-style" && property != name {
            continue;
        }
        let token = if let Some(parts) = &parts {
            let Some((_, part)) = parts.iter().find(|(p, _)| *p == name) else {
                return false;
            };
            part.to_ascii_lowercase()
        } else {
            keyword.clone()
        };
        let Some(next) = apply_css_wide_keyword(&token, initial, target.clone()) else {
            return false;
        };
        *target = next;
    }
    values.proven()
}

pub(super) fn list_property(property: &str) -> bool {
    matches!(
        property,
        "list-style" | "list-style-type" | "list-style-image" | "list-style-position"
    )
}

/// Whether any author `::marker` rule may give the marker contents directly. The cascade
/// evaluator does not place pseudo-elements, so a potentially matching non-`normal` content
/// declaration stays conservative evidence rather than being matched per element here.
pub(super) fn marker_content_may_override(cascade: Option<&sm::BuiltCssCascade>) -> bool {
    cascade.is_some_and(|cascade| {
        cascade.rules.iter().any(|rule| {
            selector_has_marker_subject(&rule.selector_ast)
                && rule.declarations.iter().any(|declaration| {
                    declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                        .any(|longhand| {
                            longhand.css_property == "content"
                                && !matches!(
                                    &longhand.value,
                                    sm::StyleValue::Keyword { value }
                                        if value.eq_ignore_ascii_case("normal")
                                            || value.eq_ignore_ascii_case("none")
                                )
                        })
                })
        })
    })
}

/// Whether any author `::marker` rule may change marker metrics or contents. Paint-only
/// color declarations are the sole safe exception here: font, content and box controls
/// can change the baseline comparison or replace the image contents. The cascade does
/// not match pseudo-elements per element, so any potentially matching rule is negative
/// evidence for the small-outside-image proof rather than a per-element fact.
pub(super) fn marker_style_may_affect_geometry(cascade: Option<&sm::BuiltCssCascade>) -> bool {
    fn paint_only(name: &str) -> bool {
        matches!(name, "color" | "background-color")
    }
    cascade.is_some_and(|cascade| {
        cascade.rules.iter().any(|rule| {
            selector_has_marker_subject(&rule.selector_ast)
                && rule.declarations.iter().any(|declaration| {
                    !paint_only(&declaration.css_property)
                        || declaration
                            .longhands
                            .iter()
                            .chain(declaration.omitted_longhand_resets.iter())
                            .any(|longhand| !paint_only(&longhand.css_property))
                })
        })
    })
}

/// Concrete object size from CSS Images 3 §5.3's default sizing algorithm with no
/// specified width or height. The default object size for a list marker is 1em square
/// (CSS Lists 3 §3.2). Missing natural dimensions are not zeroes; ratio-only images
/// are contained in that square.
fn concrete_list_image_size(
    intrinsic_width: Option<f64>,
    intrinsic_height: Option<f64>,
    intrinsic_ratio: Option<f64>,
    font_size: Option<f64>,
) -> Option<(f64, f64)> {
    let dimension = |value: Option<f64>| value.filter(|value| value.is_finite() && *value >= 0.0);
    let width = dimension(intrinsic_width);
    let height = dimension(intrinsic_height);
    if width != intrinsic_width || height != intrinsic_height {
        return None;
    }
    if let (Some(width), Some(height)) = (width, height) {
        return Some((width, height));
    }
    let ratio = intrinsic_ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0);
    if let Some(ratio) = ratio {
        match (width, height) {
            (Some(width), None) => return Some((width, width / ratio)),
            (None, Some(height)) => return Some((height * ratio, height)),
            (None, None) => {
                let em = font_size.filter(|size| size.is_finite() && *size > 0.0)?;
                return if ratio >= 1.0 {
                    Some((em, em / ratio))
                } else {
                    Some((em * ratio, em))
                };
            }
            (Some(width), Some(height)) => return Some((width, height)),
        }
    }
    let em = font_size.filter(|size| size.is_finite() && *size > 0.0)?;
    Some(match (width, height) {
        (Some(width), None) => (width, em),
        (None, Some(height)) => (em, height),
        (None, None) => (em, em),
        (Some(width), Some(height)) => (width, height),
    })
}

fn list_marker_font_size(element: &sm::Element) -> Option<f64> {
    let declaration = final_declaration(element, sm::StyleProperty::FontSize)?;
    if declaration.when.is_some() {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } if value.is_finite() && *value > 0.0 => Some(*value),
        _ => None,
    }
}

impl<'a> Context<'a> {
    fn computed_list_values(&self, id: &str) -> Option<ListStyleValues> {
        let mut values = ListStyleValues::initial();
        let chain = self.chain(id);
        for current in chain.iter().rev() {
            let Some(entry) = self.elements.get(current) else {
                continue;
            };
            let relevant: Vec<_> = entry
                .element
                .unmodeled_style
                .iter()
                .filter(|unmodeled| {
                    matches!(
                        unmodeled.css_property.as_str(),
                        "list-style" | "list-style-type" | "list-style-image"
                    )
                })
                .filter(|unmodeled| {
                    // Once list-style-type and list-style-image are modeled cascade
                    // properties their winners no longer arrive as unmodeled evidence;
                    // a legacy model can still carry them, but only when the element
                    // has no modeled declaration for the same longhand at all.
                    (unmodeled.css_property != "list-style-type" || !self.has_list_style_type(id))
                        && (unmodeled.css_property != "list-style-image"
                            || !self.has_list_style_image(id))
                })
                .collect();
            if relevant.len() > 1
                && relevant
                    .iter()
                    .any(|unmodeled| unmodeled.css_property == "list-style")
            {
                // Legacy models could keep the shorthand atomic next to a longhand. Their
                // cascade order is not recoverable from the winners alone; only a consistent
                // all-`none` combination still proves marker absence.
                let shorthand_none = relevant.iter().any(|unmodeled| {
                    unmodeled.css_property == "list-style"
                        && declaration_value_text(&unmodeled.text)
                            .trim()
                            .eq_ignore_ascii_case("none")
                });
                let longhands_none = relevant.iter().all(|unmodeled| {
                    unmodeled.css_property == "list-style"
                        || declaration_value_text(&unmodeled.text)
                            .trim()
                            .eq_ignore_ascii_case("none")
                });
                if !(shorthand_none && longhands_none) {
                    return None;
                }
            }
            for unmodeled in relevant {
                if !apply_list_declaration(&mut values, &unmodeled.css_property, &unmodeled.text) {
                    return None;
                }
            }
        }
        // The modeled cascade winner is the computed value for the element itself:
        // expansion already applied the winning declaration, css-wide keywords and
        // inheritance, so it supersedes anything reconstructable from unmodeled winners.
        if self.has_list_style_type(id) {
            values.type_ = Some(
                self.style_keyword(id, sm::StyleProperty::ListStyleType)?
                    .to_owned(),
            );
        }
        if self.has_list_style_image(id) {
            values.image = Some(self.modeled_list_image_kind(id)?);
        }
        values.proven().then_some(values)
    }

    /// Whether the expanded model carries list-style-type as a modeled style declaration
    /// for this element, unresolved or not. Its absence means extraction predates the
    /// property and the unmodeled reconstruction remains the only evidence.
    fn has_list_style_type(&self, id: &str) -> bool {
        self.elements.get(id).is_some_and(|entry| {
            entry
                .element
                .style
                .iter()
                .any(|declaration| declaration.property == sm::StyleProperty::ListStyleType)
        })
    }

    /// Whether the expanded model carries list-style-image as a modeled style
    /// declaration for this element, unresolved or not.
    fn has_list_style_image(&self, id: &str) -> bool {
        self.elements.get(id).is_some_and(|entry| {
            entry
                .element
                .style
                .iter()
                .any(|declaration| declaration.property == sm::StyleProperty::ListStyleImage)
        })
    }

    /// The marker-contents keyword a modeled list-style-image winner represents:
    /// `none` for no image contents, a non-`none` sentinel for a typed image. Any
    /// other value shape is not a proven keyword at all.
    fn modeled_list_image_kind(&self, id: &str) -> Option<String> {
        let entry = self.elements.get(id)?;
        let declaration = final_declaration(entry.element, sm::StyleProperty::ListStyleImage)?;
        if declaration.when.is_some() {
            return None;
        }
        match &declaration.value {
            sm::StyleValue::Keyword { value } if value == "none" => Some("none".to_owned()),
            sm::StyleValue::Image { .. } => Some("image".to_owned()),
            _ => None,
        }
    }

    fn list_item(&self, id: &str) -> bool {
        self.display_value(id)
            .is_some_and(|display| display == "list-item")
    }

    pub(super) fn list_properties_have_no_layout_effect(&self, id: &str) -> bool {
        let mut stack = vec![id.to_owned()];
        while let Some(current) = stack.pop() {
            if self.list_item(&current) {
                let marker_possible = self.computed_list_values(&current).is_none_or(|values| {
                    !values.no_marker_contents_proven() || self.marker_content_possible
                });
                if marker_possible {
                    return false;
                }
            }
            stack.extend(self.element_children(&current));
        }
        true
    }

    /// Whether the element has a `ul` or `ol` ancestor. Chromium forces an `li`
    /// marker inside when the item is outside those list elements; that compat quirk
    /// is part of the target engine facts used by this proof.
    fn has_list_ancestor(&self, id: &str) -> bool {
        let mut current = self.elements.get(id).and_then(|entry| entry.parent.clone());
        while let Some(candidate) = current {
            let Some(entry) = self.elements.get(&candidate) else {
                return false;
            };
            if matches!(entry.element.tag.as_str(), "ul" | "ol") {
                return true;
            }
            current = entry.parent.clone();
        }
        false
    }

    /// Conservative proof that the element's used CSS direction is `ltr`. Direction is
    /// inherited; walk the DOM chain because expansion resolves some directionality
    /// specially for `text-align: match-parent` rather than relying only on copied
    /// inherited declarations. Any unresolved declaration or non-ltr `dir` evidence is
    /// not a proof.
    fn proven_ltr_direction(&self, id: &str) -> bool {
        for candidate in self.chain(id) {
            let Some(entry) = self.elements.get(&candidate) else {
                return false;
            };
            let element = entry.element;
            if let Some(expr) = element.props.get("dir") {
                match expr {
                    sm::Expr::Literal {
                        value: Value::String(value),
                    } if value.eq_ignore_ascii_case("ltr") => {}
                    sm::Expr::Literal { value: Value::Null } | sm::Expr::Undefined => {}
                    _ => return false,
                }
            }
            let directionish = |name: &str| name.trim().eq_ignore_ascii_case("direction");
            if element
                .unmodeled_style
                .iter()
                .any(|style| directionish(&style.css_property))
                || element.unresolved_style.iter().any(|style| {
                    style
                        .text
                        .split_once(':')
                        .is_some_and(|(name, _)| directionish(name))
                })
            {
                return false;
            }
            let Some(declaration) = final_declaration(element, sm::StyleProperty::WritingDirection)
            else {
                continue;
            };
            if declaration.when.is_some() {
                return false;
            }
            match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "ltr" || value == "initial" => {
                    return true;
                }
                sm::StyleValue::Keyword { value } if value == "inherit" || value == "unset" => {}
                _ => return false,
            }
        }
        true
    }

    /// CSS Lists 3 §3.1–3.2: a list item's marker contents are the image when
    /// `list-style-image` is not none, the counter-style string when the type is not
    /// none, or nothing. Expanded models carry that generated content explicitly, so a
    /// laid-out `list-marker` box is positive geometry evidence. Marker-specific layout
    /// unresolved evidence keeps the read unknown; unrelated box evidence is handled by
    /// the ordinary geometry proof. Models without the optional marker field predate
    /// marker modeling and use the legacy declaration reconstruction below.
    pub(super) fn modeled_list_marker_unknown(&self, id: &str, node: &BoxNode) -> Option<String> {
        let entry = self.elements.get(id)?;
        let element = entry.element;
        if self.display_value(id).as_deref() != Some("list-item") {
            return None;
        }
        if let Some(marker) = element.marker.as_deref() {
            return self.expanded_list_marker_unknown(id, element, marker, node);
        }
        self.legacy_list_marker_unknown(id, element, node)
    }

    fn expanded_list_marker_unknown(
        &self,
        id: &str,
        element: &sm::Element,
        marker: &sm::ListMarker,
        node: &BoxNode,
    ) -> Option<String> {
        match &marker.content {
            sm::ListMarkerContent::None => None,
            sm::ListMarkerContent::Unresolved { reason } => {
                Some(format!("list marker geometry: {reason}"))
            }
            sm::ListMarkerContent::Image { .. } => {
                // dui-layout lays out an image marker of proven natural size as a marker
                // box. Without one, keep the narrow pre-existing proof that a small
                // outside image cannot alter the measurements this module reads.
                // Chromium puts the marker of an `li` outside a list element inside the
                // item, where the marker box is not laid out.
                let forced_inside = element.tag == "li" && !self.has_list_ancestor(id);
                let marker_id = format!("{id}::marker");
                if !forced_inside
                    && node.children.iter().any(|child| {
                        child.id == marker_id && child.kind == "list-marker" && finite(child)
                    })
                {
                    return None;
                }
                let Some(declaration) =
                    final_declaration(element, sm::StyleProperty::ListStyleImage)
                else {
                    return Some(
                        "list-style-image marker geometry is not proven: declaration evidence is missing"
                            .to_owned(),
                    );
                };
                self.outside_image_marker_unknown(id, element, declaration, node)
            }
            sm::ListMarkerContent::Text { text, .. } if text.is_empty() => None,
            sm::ListMarkerContent::Text { .. } => {
                if let Some(reason) = node
                    .unresolved
                    .iter()
                    .find(|reason| reason.contains("list marker geometry:"))
                {
                    return Some(reason.clone());
                }
                let marker_id = format!("{id}::marker");
                let proven = node.children.iter().any(|child| {
                    child.id == marker_id
                        && child.kind == "list-marker"
                        && finite(child)
                        && child.text_lines.iter().any(|fragment| fragment.list_marker)
                });
                if proven {
                    None
                } else {
                    Some("list marker geometry: marker box is missing".to_owned())
                }
            }
        }
    }

    /// Whether the narrow outside-image proof establishes that the image marker cannot
    /// change any measurement this module reads. In that case the engine's generic
    /// "image marker not laid out" entry is redundant evidence and is filtered before
    /// the ordinary geometry-unknown pass; every other image case still returns early
    /// from `expanded_list_marker_unknown` as unknown.
    pub(super) fn outside_image_marker_has_no_layout_effect(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
    ) -> bool {
        let Some(marker) = element.marker.as_deref() else {
            return false;
        };
        if !matches!(marker.content, sm::ListMarkerContent::Image { .. }) {
            return false;
        }
        let Some(declaration) = final_declaration(element, sm::StyleProperty::ListStyleImage)
        else {
            return false;
        };
        self.outside_image_marker_unknown(id, element, declaration, node)
            .is_none()
    }

    fn legacy_list_marker_unknown(
        &self,
        id: &str,
        element: &sm::Element,
        node: &BoxNode,
    ) -> Option<String> {
        const UNKNOWN_IMAGE: &str = "list-style-image marker geometry is not proven";
        const UNKNOWN_TYPE: &str = "list-style-type text marker geometry is not modeled";
        const UNKNOWN_CONTENTS: &str = "list marker contents are not proven";
        let image_declaration = final_declaration(element, sm::StyleProperty::ListStyleImage);
        if image_declaration.is_none() && !self.has_list_style_type(id) {
            return None;
        }
        if self.marker_content_possible {
            return Some(
                "list marker contents may come from a ::marker content declaration whose geometry is not modeled"
                    .to_owned(),
            );
        }
        if let Some(declaration) = image_declaration {
            if declaration.when.is_some() {
                return Some(UNKNOWN_IMAGE.to_owned());
            }
            match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "none" => {}
                sm::StyleValue::Image { .. } => {
                    return self.outside_image_marker_unknown(id, element, declaration, node);
                }
                _ => return Some(UNKNOWN_IMAGE.to_owned()),
            }
        }
        // No image contents win. The counter-style string decides; an unresolved or
        // unproven reconstruction keeps the contents unknown rather than guessed.
        match self
            .computed_list_values(id)
            .and_then(|values| values.type_)
        {
            Some(keyword) if keyword.eq_ignore_ascii_case("none") => None,
            Some(_) => Some(UNKNOWN_TYPE.to_owned()),
            None => Some(UNKNOWN_CONTENTS.to_owned()),
        }
    }

    /// Conservative boundary for a modeled image marker. CSS Lists 3 §3.2 gives the
    /// image precedence over the counter-style string and makes it an anonymous inline
    /// replaced element followed by one space. An inside marker participates directly
    /// in inline layout and stays unknown. For Chromium's outside image marker, the
    /// horizontal position is outside the principal border box and does not move the
    /// contents; vertically the content is pushed down only when the marker ascent is
    /// taller than the first content baseline. In LTR the left overflow is outside the
    /// scrollable overflow area's end edges. Therefore a loaded image whose concrete
    /// height fits under the first direct line baseline cannot change any measurement
    /// this module reads. The item's own strut keeps the marker's trailing-space ascent
    /// within that same line baseline when no `::marker` rule can alter marker metrics.
    fn outside_image_marker_unknown(
        &self,
        id: &str,
        element: &sm::Element,
        declaration: &sm::StyleDeclaration,
        node: &BoxNode,
    ) -> Option<String> {
        const UNKNOWN: &str = "list-style-image marker geometry is not proven";
        let (paint, intrinsic_width, intrinsic_height, intrinsic_ratio) = match &declaration.value {
            sm::StyleValue::Image {
                paint,
                intrinsic_width,
                intrinsic_height,
                intrinsic_ratio,
            } => (paint, *intrinsic_width, *intrinsic_height, *intrinsic_ratio),
            _ => return Some(UNKNOWN.to_owned()),
        };
        match keyword_final_value(element, sm::StyleProperty::ListStylePosition, "outside") {
            Some("inside") => return Some(
                "list-style-image creates an inside marker whose inline geometry is not modeled"
                    .to_owned(),
            ),
            Some("outside") => {}
            _ => return Some(UNKNOWN.to_owned()),
        }
        if element.tag == "li" && !self.has_list_ancestor(id) {
            return Some(
                "list-style-image uses Chromium's forced inside marker outside a list element"
                    .to_owned(),
            );
        }
        if !horizontal_axis(&self.elements, id)
            || !self.proven_ltr_direction(id)
            || self.marker_style_may_affect_geometry
        {
            return Some(UNKNOWN.to_owned());
        }
        let (natural_width, natural_height, ratio) = if matches!(paint, sm::FillPaint::Image { .. })
        {
            if intrinsic_width.is_none() && intrinsic_height.is_none() && intrinsic_ratio.is_none()
            {
                // Missing resource evidence is not evidence that the resource has no
                // natural dimensions. Only gradients inherently lack intrinsic dimensions.
                return Some(UNKNOWN.to_owned());
            }
            (intrinsic_width, intrinsic_height, intrinsic_ratio)
        } else {
            (None, None, None)
        };
        let Some((_, image_height)) = concrete_list_image_size(
            natural_width,
            natural_height,
            ratio,
            list_marker_font_size(element),
        ) else {
            return Some(UNKNOWN.to_owned());
        };
        let Some(zoom) = self.effective_zoom(id) else {
            return Some(UNKNOWN.to_owned());
        };
        let Some(baseline) = direct_first_line_baseline(node) else {
            return Some(UNKNOWN.to_owned());
        };
        if image_height * zoom <= baseline + EPSILON {
            None
        } else {
            Some(UNKNOWN.to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ListStyleValues, apply_list_declaration};
    use crate::layout_reads::tests::{
        dependency_context, element, location, measured_line_box, test_box,
    };
    use dui_core::source_model as sm;
    use dui_layout::{BoxNode, LayoutFacts};

    #[test]
    fn list_style_none_parses_as_no_marker_type_or_image() {
        let mut values = ListStyleValues::initial();
        assert!(apply_list_declaration(&mut values, "list-style", "none"));
        assert!(values.no_marker_contents_proven());
        assert!(apply_list_declaration(
            &mut values,
            "list-style",
            "none url(marker.png)"
        ));
        assert!(!values.no_marker_contents_proven());
        assert!(apply_list_declaration(
            &mut values,
            "list-style-image",
            "list-style:inside none;"
        ));
        assert!(values.no_marker_contents_proven());
        assert!(apply_list_declaration(&mut values, "list-style", "decimal"));
        assert_eq!(values.image.as_deref(), Some("none"));
        assert_eq!(values.type_.as_deref(), Some("decimal"));
        assert!(!values.no_marker_contents_proven());
        assert!(!apply_list_declaration(
            &mut values,
            "list-style-image",
            "list-style:var(--unknown)"
        ));
    }

    fn expanded_marker(content: sm::ListMarkerContent) -> sm::ListMarker {
        sm::ListMarker {
            position: sm::ListMarkerPosition::Outside,
            content,
            font: sm::ListMarkerFont::Resolved(Box::new(sm::ListMarkerFontResolved {
                family: sm::StyleValue::Keyword {
                    value: "sans-serif".to_owned(),
                },
                size: sm::StyleValue::Length {
                    value: 16.0,
                    unit: sm::LengthUnit::Px,
                },
                weight: sm::StyleValue::Number { value: 400.0 },
                style: sm::StyleValue::Keyword {
                    value: "normal".to_owned(),
                },
                letter_spacing: sm::StyleValue::Keyword {
                    value: "normal".to_owned(),
                },
                line_height: sm::StyleValue::Keyword {
                    value: "normal".to_owned(),
                },
                white_space: sm::StyleValue::Keyword {
                    value: "pre".to_owned(),
                },
                text_transform: sm::StyleValue::Keyword {
                    value: "none".to_owned(),
                },
                variant_numeric: sm::StyleValue::Keyword {
                    value: "tabular-nums".to_owned(),
                },
            })),
            color: None,
            location: location(),
        }
    }

    fn laid_out_marker_box(owner: &str) -> BoxNode {
        let mut marker = measured_line_box();
        marker.id = format!("{owner}::marker");
        marker.kind = "list-marker".to_owned();
        marker.tag = None;
        marker.text_lines[0].list_marker = true;
        marker
    }

    #[test]
    fn expanded_text_marker_discharges_when_the_marker_box_is_laid_out() {
        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(sm::ListMarkerContent::Text {
            text: "1. ".to_owned(),
            counter_style: Some("decimal".to_owned()),
        })));
        let root = sm::Node::Element(item);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        let node = test_box(
            "item",
            "li",
            0.0,
            0.0,
            100.0,
            20.0,
            vec![laid_out_marker_box("item")],
        );
        assert_eq!(context.modeled_list_marker_unknown("item", &node), None);
    }

    #[test]
    fn expanded_text_marker_stays_unknown_without_positive_layout_evidence() {
        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(sm::ListMarkerContent::Text {
            text: "1. ".to_owned(),
            counter_style: Some("decimal".to_owned()),
        })));
        let root = sm::Node::Element(item);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        let missing = test_box("item", "li", 0.0, 0.0, 100.0, 20.0, Vec::new());
        assert_eq!(
            context.modeled_list_marker_unknown("item", &missing),
            Some("list marker geometry: marker box is missing".to_owned())
        );

        let mut unresolved = test_box(
            "item",
            "li",
            0.0,
            0.0,
            100.0,
            20.0,
            vec![laid_out_marker_box("item")],
        );
        unresolved.unresolved.push(
            "list marker geometry: outside alignment to a descendant block's first line is not modeled"
                .to_owned(),
        );
        assert_eq!(
            context.modeled_list_marker_unknown("item", &unresolved),
            Some(
                "list marker geometry: outside alignment to a descendant block's first line is not modeled"
                    .to_owned()
            )
        );
    }

    #[test]
    fn expanded_marker_absence_and_expanded_content_unknowns_are_explicit() {
        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(sm::ListMarkerContent::None)));
        let root = sm::Node::Element(item);
        let facts = LayoutFacts::new();
        let context = dependency_context(&root, &facts);
        let node = test_box("item", "li", 0.0, 0.0, 100.0, 20.0, Vec::new());
        assert_eq!(context.modeled_list_marker_unknown("item", &node), None);

        let mut item = element("item", "li", Vec::new());
        item.marker = Some(Box::new(expanded_marker(
            sm::ListMarkerContent::Unresolved {
                reason: "the list-item counter is not proven".to_owned(),
            },
        )));
        let root = sm::Node::Element(item);
        let context = dependency_context(&root, &facts);
        assert_eq!(
            context.modeled_list_marker_unknown("item", &node),
            Some("list marker geometry: the list-item counter is not proven".to_owned())
        );
    }
}
