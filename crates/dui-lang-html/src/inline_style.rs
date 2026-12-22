//! Reads the declarations of a `style` attribute into the source model.

use dui_core::source_model as m;
use dui_css::properties::direct;

pub(super) fn inline_style_declarations(
    inline: &str,
    location: &m::Location,
    drops: &mut Vec<m::Diagnostic>,
) -> (
    Vec<m::StyleDeclaration>,
    Vec<m::UnresolvedStyle>,
    Vec<m::UnmodeledStyle>,
) {
    let mut style = Vec::new();
    let mut unsupported = Vec::new();
    let mut unmodeled = Vec::new();
    let mut background_input = dui_css::cascade::BackgroundInput::default();
    let mut mask_input = dui_css::mask::MaskInput::default();
    for piece in dui_css::split_declarations(inline) {
        let piece = piece.trim();
        let Some((name, value)) = piece.split_once(':') else {
            continue;
        };
        let Some(name) = dui_css::supports::declaration_property_name(name.trim()) else {
            continue;
        };
        let raw_value = value.trim();
        let (value_without_importance, importance) =
            dui_css::syntax::split_declaration_importance(raw_value);
        let value = if importance == Some(true) {
            value_without_importance
        } else {
            raw_value
        };
        if dui_css::legacy::invalid_declaration(&name, value) {
            continue;
        }
        background_input.push(&name, value);
        mask_input.push_with_importance(&name, value, importance == Some(true));
    }
    let has_background_input = background_input.present();
    let mut background_values =
        has_background_input.then(|| dui_css::cascade::compose_background(&background_input));
    // Mask longhands compose into one value, as the background longhands do.
    let has_mask_input = mask_input.present();
    let mut mask_value = has_mask_input.then(|| mask_input.inline_value());
    for piece in dui_css::split_declarations(inline) {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        let Some((name, value)) = piece.split_once(':') else {
            unsupported.push(m::UnresolvedStyle {
                css_property: None,
                syntax: m::StyleSyntax::Inline,
                text: format!("{piece};"),
                reason: "Malformed inline CSS declaration".into(),
                location: location.clone(),
            });
            continue;
        };
        let raw_name = name.trim();
        let Some(name) = dui_css::supports::declaration_property_name(raw_name) else {
            continue;
        };
        let raw_value = value.trim();
        let (value_without_importance, importance) =
            dui_css::syntax::split_declaration_importance(raw_value);
        let important = importance == Some(true);
        let value = if important {
            value_without_importance.to_owned()
        } else {
            raw_value.to_owned()
        };
        if dui_css::legacy::invalid_declaration(&name, &value) {
            // The drop is correct per CSS Syntax 3 §5.3, but it is never silent.
            drops.push(dui_css::invalid_css_declaration_diagnostic(
                &name,
                &value,
                location.clone(),
            ));
            continue;
        }
        let from = m::StyleSource {
            syntax: m::StyleSyntax::Inline,
            text: format!("{name}: {raw_value};"),
            location: location.clone(),
        };
        let declaration = dui_css::expand_declaration(&name, &value, important, from);
        let shared_background =
            has_background_input && dui_css::cascade::background_input_property(&name);
        let shared_mask = has_mask_input && dui_css::mask::input_property(&name);
        let mut emitted = false;
        for longhand in declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
        {
            if dui_css::motion::CSS_PROPERTIES.contains(&longhand.css_property.as_str()) {
                dui_css::motion::record_inline(
                    &mut unmodeled,
                    &mut unsupported,
                    &longhand.css_property,
                    &declaration.from.text,
                    location,
                );
                emitted = true;
                continue;
            }
            // A property that holds several model values, written itself or reset by a
            // shorthand such as `font`, keeps its place in the order of the declarations.
            let written = if name == longhand.css_property {
                Some(value.as_str())
            } else if let m::StyleValue::Keyword { value } = &longhand.value {
                Some(value.as_str())
            } else {
                None
            };
            if let Some(parts) =
                written.and_then(|written| dui_css::simple::split(&longhand.css_property, written))
            {
                emitted = true;
                style.extend(
                    parts
                        .into_iter()
                        .map(|(property, value)| m::StyleDeclaration {
                            important: importance,
                            property,
                            value,
                            when: None,
                            provenance: None,
                            cascade: None,
                            font_size_evidence: None,
                            from: declaration.from.clone(),
                        }),
                );
                continue;
            }
            for property in model_properties(&longhand.css_property, &longhand.value) {
                if shared_background
                    && dui_css::cascade::background_composed_model_property(property)
                    || shared_mask && property == m::StyleProperty::MaskLayers
                {
                    continue;
                }
                emitted = true;
                // One CSS declaration can hold several model values, such as the axes of
                // `transform-origin`. Nothing competes here, so each takes its own part.
                let part = matches!(longhand.value, m::StyleValue::Unresolved { .. })
                    .then(|| dui_css::value::shorthand(&longhand.css_property, &value))
                    .flatten()
                    .and_then(|parts| {
                        parts
                            .into_iter()
                            .find(|(part, _)| *part == property)
                            .map(|(_, value)| value)
                    })
                    .or_else(|| {
                        dui_css::corner_radius::inline_value(
                            &longhand.css_property,
                            property,
                            &longhand.value,
                        )
                    });
                let value = if let Some(part) = part {
                    part
                } else if dui_core::source_model::accepts_style_value(property, &longhand.value) {
                    longhand.value.clone()
                } else if let Some(weight) = named_weight(property, &longhand.value) {
                    weight
                } else if let Some(value) =
                    css_wide_value(&longhand.css_property, property, &longhand.value)
                {
                    value
                } else {
                    m::StyleValue::Unresolved {
                        text: longhand_text(&longhand.value),
                        reason: "CSS value has no neutral typed representation for this property"
                            .into(),
                        refinement: None,
                    }
                };
                style.push(m::StyleDeclaration {
                    important: importance,
                    property,
                    value,
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: declaration.from.clone(),
                });
            }
        }
        if shared_background {
            emitted = true;
            if let Some(values) = background_values.take() {
                for (property, value) in values {
                    style.push(m::StyleDeclaration {
                        important: importance,
                        property,
                        value,
                        when: None,
                        provenance: None,
                        cascade: None,
                        font_size_evidence: None,
                        from: declaration.from.clone(),
                    });
                }
            }
        }
        if shared_mask {
            emitted = true;
            if let Some((value, importance)) = mask_value.take() {
                style.push(m::StyleDeclaration {
                    important: importance,
                    property: m::StyleProperty::MaskLayers,
                    value,
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: declaration.from.clone(),
                });
            }
        }
        if let Some(property) = dui_css::properties::composition_input(&name)
            && !style
                .iter()
                .any(|entry| entry.property == property && entry.from == declaration.from)
        {
            emitted = true;
            style.push(m::StyleDeclaration {
                important: importance,
                property,
                value: m::StyleValue::Unresolved {
                    text: value.clone(),
                    reason: dui_css::syntax::INLINE_COMPOSITION_REASON.into(),
                    refinement: None,
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: declaration.from.clone(),
            });
        }
        if !emitted && !name.starts_with("--") {
            let effect = dui_css::property_effects::classify(&name);
            let text = format!("{name}: {value};");
            unmodeled.push(m::UnmodeledStyle {
                substituted_value: None,
                css_property: name.clone(),
                syntax: m::StyleSyntax::Inline,
                text: text.clone(),
                affects_paint: effect.affects_paint,
                affects_layout: effect.affects_layout,
                location: location.clone(),
            });
            if effect.degrades() {
                unsupported.push(m::UnresolvedStyle {
                    css_property: Some(name.clone()),
                    syntax: m::StyleSyntax::Inline,
                    text,
                    reason: format!("unmodeled property {name}"),
                    location: location.clone(),
                });
            }
        }
    }
    (style, unsupported, unmodeled)
}

pub(super) fn longhand_text(value: &m::StyleValue) -> String {
    match value {
        m::StyleValue::Unresolved { text, .. } => text.clone(),
        m::StyleValue::Keyword { value } => value.clone(),
        m::StyleValue::Color { value, .. } => value.clone(),
        m::StyleValue::Number { value } => value.to_string(),
        m::StyleValue::Length { value, unit } => format!("{value}{}", length_unit_text(*unit)),
        _ => "CSS value".into(),
    }
}

fn length_unit_text(unit: m::LengthUnit) -> &'static str {
    match unit {
        m::LengthUnit::Px => "px",
        m::LengthUnit::Dp => "dp",
        m::LengthUnit::Sp => "sp",
        m::LengthUnit::Rem => "rem",
        m::LengthUnit::Em => "em",
        m::LengthUnit::Ch => "ch",
        m::LengthUnit::Ex => "ex",
        m::LengthUnit::Cap => "cap",
        m::LengthUnit::Ic => "ic",
        m::LengthUnit::Lh => "lh",
        m::LengthUnit::Rlh => "rlh",
        m::LengthUnit::Rex => "rex",
        m::LengthUnit::Rch => "rch",
        m::LengthUnit::Rcap => "rcap",
        m::LengthUnit::Ric => "ric",
        m::LengthUnit::Percent => "%",
        m::LengthUnit::Vw => "vw",
        m::LengthUnit::Vh => "vh",
        m::LengthUnit::Svw => "svw",
        m::LengthUnit::Svh => "svh",
        m::LengthUnit::Lvw => "lvw",
        m::LengthUnit::Lvh => "lvh",
        m::LengthUnit::Dvw => "dvw",
        m::LengthUnit::Dvh => "dvh",
        m::LengthUnit::Vmin => "vmin",
        m::LengthUnit::Vmax => "vmax",
        m::LengthUnit::Cqw => "cqw",
        m::LengthUnit::Cqh => "cqh",
        m::LengthUnit::Cqi => "cqi",
        m::LengthUnit::Cqb => "cqb",
        m::LengthUnit::Cqmin => "cqmin",
        m::LengthUnit::Cqmax => "cqmax",
        m::LengthUnit::Pt => "pt",
    }
}

/// The number of the weight names the `font` shorthand writes (CSS Fonts 4 §2.2).
fn named_weight(property: m::StyleProperty, value: &m::StyleValue) -> Option<m::StyleValue> {
    let m::StyleValue::Keyword { value } = value else {
        return None;
    };
    let value = match value.as_str() {
        "normal" => 400.0,
        "bold" => 700.0,
        _ => return None,
    };
    (property == m::StyleProperty::FontWeight).then_some(m::StyleValue::Number { value })
}

/// `initial` as the initial value of the property's definition and `unset` as `inherit` or
/// that initial value (CSS Cascade 5 §7.3), where the model has no keyword for them.
fn css_wide_value(
    css_property: &str,
    property: m::StyleProperty,
    value: &m::StyleValue,
) -> Option<m::StyleValue> {
    let m::StyleValue::Keyword { value } = value else {
        return None;
    };
    let facts = dui_css::property_values::facts(css_property)?;
    let value = match value.as_str() {
        "unset" if facts.inherited == "yes" => m::StyleValue::Keyword {
            value: "inherit".into(),
        },
        "initial" | "unset" => {
            let value = dui_css::cascade::typed_value(css_property, &facts.initial);
            named_weight(property, &value).unwrap_or(value)
        }
        _ => return None,
    };
    dui_core::source_model::accepts_style_value(property, &value).then_some(value)
}

pub(super) fn model_properties(css_property: &str, value: &m::StyleValue) -> Vec<m::StyleProperty> {
    use m::StyleProperty as P;
    if css_property == "grid-template-columns" {
        return dui_css::properties::projected(css_property, value);
    }
    if let Some(radii) = dui_css::corner_radius::inline_properties(css_property) {
        return radii.to_vec();
    }
    let mut out: Vec<P> = direct()
        .filter_map(|(name, property)| (name == css_property).then_some(property))
        .collect();
    match css_property {
        "overflow" => out.extend([P::OverflowX, P::OverflowY]),
        "padding-left" => out.push(P::PaddingStart),
        "padding-right" => out.push(P::PaddingEnd),
        "padding-block-start" => out.push(P::PaddingTop),
        "padding-block-end" => out.push(P::PaddingBottom),
        "margin-left" => out.push(P::MarginStart),
        "margin-right" => out.push(P::MarginEnd),
        "margin-block-start" => out.push(P::MarginTop),
        "margin-block-end" => out.push(P::MarginBottom),
        "inline-size" => out.push(P::Width),
        "block-size" => out.push(P::Height),
        "min-inline-size" => out.push(P::MinWidth),
        "min-block-size" => out.push(P::MinHeight),
        "max-inline-size" => out.push(P::MaxWidth),
        "max-block-size" => out.push(P::MaxHeight),
        "overflow-inline" => out.push(P::OverflowX),
        "overflow-block" => out.push(P::OverflowY),
        _ => {}
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::inline_style_declarations;
    use crate::{extraction::extract_with_assets, tests::find_class};
    use dui_core::source_model as m;
    use std::{fs, path::Path};

    #[test]
    fn inline_inputs_of_a_composed_value_keep_their_own_declarations() {
        use m::StyleProperty as P;
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let read = |css: &str| inline_style_declarations(css, &location, &mut Vec::new());
        let texts = |css: &str, property: P| {
            let mut texts: Vec<_> = read(css)
                .0
                .into_iter()
                .filter(|declaration| declaration.property == property)
                .map(|declaration| declaration.from.text)
                .collect();
            texts.dedup();
            texts
        };
        // Expansion composes them with the rules, so each one stays, also `none`.
        assert_eq!(
            texts("transform: none; scale: 2; rotate: 10deg", P::Transform),
            ["transform: none;", "scale: 2;", "rotate: 10deg;"]
        );
        assert_eq!(
            texts(
                "border-image-slice: 10; border: 1px solid; border-image-width: 3px",
                P::BorderImage
            ),
            [
                "border-image-slice: 10;",
                "border: 1px solid;",
                "border-image-width: 3px;"
            ]
        );
        assert!(read("border-image-slice: 10").2.is_empty());
        // The offset shorthand sets five longhands. Four have no model property yet, so they
        // stay visible, and a later declaration replaces an earlier one.
        let (style, unresolved, unmodeled) = read(
            "offset-path: path('M0 0 L9 0'); offset-distance: 50%; offset: path('M0 0 L5 0') 10%",
        );
        assert!(matches!(
            style.iter().rfind(|d| d.property == P::OffsetDistance),
            Some(m::StyleDeclaration { value: m::StyleValue::Length { value, .. }, .. })
                if *value == 10.0
        ));
        let mut names: Vec<_> = unmodeled.iter().map(|e| e.css_property.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "offset-anchor",
                "offset-path",
                "offset-position",
                "offset-rotate"
            ]
        );
        assert!(unmodeled.iter().all(|entry| entry.text.contains("L5 0")));
        assert_eq!(unresolved.len(), 4);
        // An important declaration keeps its place (Chrome 161).
        let kept = read("offset-path: path('M0 0 L9 0') !important; offset: none").2;
        assert!(
            kept.iter()
                .any(|entry| entry.css_property == "offset-path" && entry.text.contains("L9 0"))
        );
    }

    #[test]
    fn inline_grid_projection_depends_on_the_typed_value() {
        use m::StyleProperty as P;
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let read = |raw: &str| {
            inline_style_declarations(
                &format!("grid-template-columns:{raw}"),
                &location,
                &mut Vec::new(),
            )
            .0
        };
        let explicit = read("2.25rem repeat(24, minmax(0px, 1fr)) !important");
        assert_eq!(explicit.len(), 1);
        assert_eq!(explicit[0].property, P::GridTemplateColumns);
        assert_eq!(explicit[0].important, Some(true));
        assert!(matches!(&explicit[0].value, m::StyleValue::Tracks{tracks} if tracks.len()==25));
        let responsive = read("repeat(auto-fit,minmax(90px,1fr))");
        assert_eq!(responsive.len(), 1);
        assert_eq!(responsive[0].property, P::GridColumnMinimum);
        assert_eq!(responsive[0].important, Some(false));
        assert!(matches!(
            responsive[0].value,
            m::StyleValue::Length {
                value: 90.0,
                unit: m::LengthUnit::Px
            }
        ));
        let unresolved = read("var(--unknown)");
        assert_eq!(unresolved.len(), 2);
        for property in [P::GridColumnMinimum, P::GridTemplateColumns] {
            assert!(
                unresolved.iter().any(|s| s.property == property
                    && matches!(s.value, m::StyleValue::Unresolved { .. })),
                "{unresolved:?}"
            );
        }
    }

    #[test]
    fn inline_background_uses_shared_layered_fill_composition() {
        use m::StyleProperty as P;
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let declarations = inline_style_declarations(
            "background-color: rgb(17, 24, 39); background-image: radial-gradient(#cecece 0.8px, transparent 0.8px); background-size: 20px 20px",
            &location,
            &mut Vec::new(),
        )
        .0;
        let value = |property| {
            declarations
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| &declaration.value)
        };
        assert!(
            matches!(
                value(P::Background),
                Some(m::StyleValue::Color { value, .. }) if value == "#111827"
            ),
            "background color: {declarations:?}"
        );
        let Some(m::StyleValue::FillLayers { layers }) = value(P::FillLayers) else {
            panic!("background shorthand must compose fill layers: {declarations:?}")
        };
        assert_eq!(layers.len(), 1);
        assert_eq!(
            layers[0].size,
            Some(m::FillSize::Explicit {
                width: Some(m::LengthSum::px(20.0)),
                height: Some(m::LengthSum::px(20.0)),
            })
        );
        assert!(matches!(
            value(P::DotColor),
            Some(m::StyleValue::Color { value, .. }) if value == "#cecece"
        ));
        assert!(matches!(
            value(P::TileWidth),
            Some(m::StyleValue::Length {
                value: 20.0,
                unit: m::LengthUnit::Px
            })
        ));
        assert!(
            !declarations.iter().any(|declaration| matches!(
                &declaration.value,
                m::StyleValue::Unresolved { reason, .. }
                    if reason == "CSS value has no neutral typed representation for this property"
            )),
            "composition must not emit cross-projection placeholders: {declarations:?}"
        );
    }

    #[test]
    fn an_inline_corner_has_both_of_its_radii() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><body><div class="two" style="border-radius:30px / 10px"></div><div class="one" style="border-top-left-radius:5px"></div></body></html>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let document = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let radii = |class: &str| {
            let element = find_class(document, class).expect(class);
            [
                m::StyleProperty::BorderTopLeftRadius,
                m::StyleProperty::BorderTopLeftRadiusY,
            ]
            .map(|property| {
                let mut declarations = element.style.iter();
                declarations
                    .find(|declaration| declaration.property == property)
                    .map(|declaration| declaration.value.clone())
            })
        };
        let px = |value| {
            Some(m::StyleValue::Length {
                value,
                unit: m::LengthUnit::Px,
            })
        };
        assert_eq!(radii("two"), [px(30.0), px(10.0)]);
        // One radius takes back the vertical one a style sheet may have given.
        let auto = Some(m::StyleValue::Keyword {
            value: "auto".into(),
        });
        assert_eq!(radii("one"), [px(5.0), auto]);
    }

    #[test]
    fn empty_inline_declaration_values_keep_the_model_valid() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><body><div class="bar" style="width:;transform:translateX(0%);"></div><div class="thumb" style="height: !important;--gap:;margin:;color:red"></div></body></html>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        m::validate(&extraction.model).expect("empty inline values must not invalidate the model");
        let root_node = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let unresolved_text = |class: &str, property: m::StyleProperty| {
            find_class(root_node, class)
                .expect(class)
                .style
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| {
                    if let m::StyleValue::Unresolved { text, .. } = &declaration.value {
                        Some(text.clone())
                    } else {
                        None
                    }
                })
        };
        assert_eq!(
            unresolved_text("bar", m::StyleProperty::Width),
            Some(Some("width: ;".into()))
        );
        let thumb = find_class(root_node, "thumb").expect("thumb");
        assert!(
            thumb.style.iter().any(
                |declaration| declaration.property == m::StyleProperty::Color
                    && !matches!(declaration.value, m::StyleValue::Unresolved { .. })
            ),
            "a later supported declaration survives: {thumb:#?}"
        );
        assert!(
            thumb.style.iter().all(|declaration| {
                !matches!(&declaration.value, m::StyleValue::Unresolved { text, .. } if text.trim().is_empty())
            }),
            "{thumb:#?}"
        );
    }

    #[test]
    fn inline_transform_origin_gives_each_axis_its_own_value() {
        let (style, unresolved, unmodeled) = inline_style_declarations(
            "transform-origin: 0 25% 4px",
            &m::Location {
                file: "x.html".into(),
                start: 0,
                end: 0,
                line: 1,
                column: 1,
            },
            &mut Vec::new(),
        );
        assert!(unresolved.is_empty() && unmodeled.is_empty());
        let values: Vec<_> = style
            .iter()
            .map(|d| (d.property, d.value.clone()))
            .collect();
        let length = |value, unit| m::StyleValue::Length { value, unit };
        assert_eq!(
            values,
            [
                (
                    m::StyleProperty::TransformOriginX,
                    length(0.0, m::LengthUnit::Px)
                ),
                (
                    m::StyleProperty::TransformOriginY,
                    length(25.0, m::LengthUnit::Percent)
                ),
                (
                    m::StyleProperty::TransformOriginZ,
                    length(4.0, m::LengthUnit::Px)
                ),
            ]
        );
    }

    #[test]
    fn inline_reflections_and_mask_box_images_are_read() {
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let read = |inline: &str| inline_style_declarations(inline, &location, &mut Vec::new());
        let (style, unresolved, unmodeled) = read("-webkit-box-reflect: right 3px");
        assert!(
            unresolved.is_empty() && unmodeled.is_empty(),
            "{unmodeled:#?}"
        );
        assert!(matches!(
            style.as_slice(),
            [m::StyleDeclaration {
                property: m::StyleProperty::Reflection,
                value: m::StyleValue::Reflection {
                    direction: m::ReflectionDirection::Right,
                    ..
                },
                ..
            }]
        ));
        // The mask box image declarations wait for the cascade, which composes them with
        // the stylesheet's parts, one longhand at a time.
        let (style, unresolved, unmodeled) = read(
            "-webkit-mask-box-image: url(a.png) 10 / 4px; -webkit-mask-box-image-repeat: round",
        );
        assert!(
            unresolved.is_empty() && unmodeled.is_empty(),
            "{unmodeled:#?}"
        );
        assert!(
            style.iter().all(|declaration| {
                declaration.property == m::StyleProperty::MaskBorder
                    && matches!(&declaration.value, m::StyleValue::Unresolved { reason, .. }
                        if reason == dui_css::syntax::INLINE_COMPOSITION_REASON)
            }) && !style.is_empty(),
            "{style:#?}"
        );
    }

    #[test]
    fn inline_style_declarations_track_parsed_importance() {
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let (style, unresolved, _) = inline_style_declarations(
            "color: red !important; width: 10px; opacity: 0.5 !\\69 mportant",
            &location,
            &mut Vec::new(),
        );
        assert!(unresolved.is_empty(), "{unresolved:#?}");
        let importance = |property| {
            style
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| declaration.important)
        };
        assert_eq!(importance(m::StyleProperty::Color), Some(Some(true)));
        assert_eq!(importance(m::StyleProperty::Width), Some(Some(false)));
        assert_eq!(importance(m::StyleProperty::Opacity), Some(Some(true)));
    }

    #[test]
    fn inline_font_writes_a_numeric_weight_and_resets_size_adjust_in_order() {
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let last = |css: &str, property| {
            let (style, unresolved, _) = inline_style_declarations(css, &location, &mut Vec::new());
            assert!(unresolved.is_empty(), "{unresolved:#?}");
            style
                .iter()
                .rfind(|declaration| declaration.property == property)
                .map(|declaration| declaration.value.clone())
        };
        let none = m::StyleValue::Keyword {
            value: "none".into(),
        };
        let css = "font-size-adjust:.6;font:bold 20px Arial";
        assert_eq!(last(css, m::StyleProperty::FontSizeAdjust), Some(none));
        assert_eq!(
            last(css, m::StyleProperty::FontWeight),
            Some(m::StyleValue::Number { value: 700.0 })
        );
        let css = "font:20px Arial;font-size-adjust:.6";
        assert_eq!(
            last(css, m::StyleProperty::FontSizeAdjust),
            Some(m::StyleValue::Number { value: 0.6 })
        );
        assert_eq!(
            last(css, m::StyleProperty::FontWeight),
            Some(m::StyleValue::Number { value: 400.0 })
        );
        let keyword = |value: &str| {
            Some(m::StyleValue::Keyword {
                value: value.into(),
            })
        };
        assert_eq!(
            last("font:initial", m::StyleProperty::FontWeight),
            Some(m::StyleValue::Number { value: 400.0 })
        );
        assert_eq!(
            last("font:initial", m::StyleProperty::FontSize),
            keyword("medium")
        );
        assert_eq!(
            last("font-style:unset", m::StyleProperty::FontStyle),
            keyword("inherit")
        );
    }

    #[test]
    fn font_units_fixture_parses_every_font_relative_unit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/font-units");
        let extraction = extract_with_assets(&root, Path::new("index.html")).expect("extract");
        let cascade = extraction
            .model
            .built_css_cascade
            .as_ref()
            .expect("built CSS cascade");
        let mut seen = Vec::new();
        for rule in &cascade.rules {
            for declaration in &rule.declarations {
                for longhand in &declaration.longhands {
                    if let m::StyleValue::Length { unit, .. } = longhand.value {
                        seen.push(unit);
                    }
                }
            }
        }
        for unit in [
            m::LengthUnit::Ch,
            m::LengthUnit::Ex,
            m::LengthUnit::Cap,
            m::LengthUnit::Ic,
            m::LengthUnit::Lh,
            m::LengthUnit::Rlh,
        ] {
            assert!(seen.contains(&unit), "missing {unit:?} in {seen:?}");
        }
    }
}
