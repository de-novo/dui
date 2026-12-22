//! Inline prefixed per-axis longhands. Chrome 159 cascades `-webkit-border-horizontal-spacing`,
//! `-webkit-border-vertical-spacing` and `-webkit-transform-origin-x|y|z` as longhands of
//! `border-spacing` and `transform-origin` (a later one overrides that axis; measured with
//! getComputedStyle). The model keeps one declaration for both axes and has no input for
//! these spellings, so an inline one makes every value it could override unresolved instead
//! of leaving the shorthand or user-agent value standing.

use dui_core::source_model as sm;

fn overridden(css_property: &str) -> &'static [sm::StyleProperty] {
    use sm::StyleProperty as P;
    match css_property {
        "-webkit-border-horizontal-spacing" | "-webkit-border-vertical-spacing" => {
            &[P::BorderSpacing]
        }
        "-webkit-transform-origin-x"
        | "-webkit-transform-origin-y"
        | "-webkit-transform-origin-z" => &[P::TransformOriginX, P::TransformOriginY],
        _ => &[],
    }
}

pub(super) fn guard_inline_prefixed_axes(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node {
        let inline: Vec<(String, String, bool)> = element
            .unresolved_style
            .iter()
            .filter(|style| style.syntax == sm::StyleSyntax::Inline)
            .filter_map(|style| {
                let name = style.css_property.as_deref()?.to_ascii_lowercase();
                let important = style.text.to_ascii_lowercase().contains("!important");
                (!overridden(&name).is_empty()).then(|| (name, style.text.clone(), important))
            })
            .collect();
        for (name, text, important) in inline {
            let reason = format!(
                "inline `{name}` overrides one axis of a value the model keeps as one declaration for every axis"
            );
            for property in overridden(&name) {
                let mut found = false;
                for declaration in element
                    .style
                    .iter_mut()
                    .filter(|declaration| declaration.property == *property)
                {
                    found = true;
                    // An important stylesheet winner still beats a normal inline longhand.
                    let beats_inline = declaration.from.syntax != sm::StyleSyntax::Inline
                        && declaration.important == Some(true)
                        && !important;
                    if !beats_inline {
                        declaration.value = sm::StyleValue::Unresolved {
                            text: text.clone(),
                            reason: reason.clone(),
                            refinement: None,
                        };
                    }
                }
                if !found {
                    element.style.push(sm::StyleDeclaration {
                        property: *property,
                        value: sm::StyleValue::Unresolved {
                            text: text.clone(),
                            reason: reason.clone(),
                            refinement: None,
                        },
                        important: Some(important),
                        when: None,
                        provenance: None,
                        cascade: None,
                        font_size_evidence: None,
                        from: sm::StyleSource {
                            syntax: sm::StyleSyntax::Inline,
                            text: text.clone(),
                            location: element.location.clone(),
                        },
                    });
                }
            }
        }
    }
    for child in node.children_mut() {
        guard_inline_prefixed_axes(child);
    }
}
