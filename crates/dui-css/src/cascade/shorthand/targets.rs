//! The longhands every shorthand writes.

pub(in crate::cascade) fn shorthand_targets(name: &str) -> Option<Vec<&'static str>> {
    let sides = ["top", "right", "bottom", "left"];
    let border_sides: Vec<&'static str> = sides
        .iter()
        .flat_map(|side| {
            [
                match *side {
                    "top" => "border-top-width",
                    "right" => "border-right-width",
                    "bottom" => "border-bottom-width",
                    _ => "border-left-width",
                },
                match *side {
                    "top" => "border-top-style",
                    "right" => "border-right-style",
                    "bottom" => "border-bottom-style",
                    _ => "border-left-style",
                },
                match *side {
                    "top" => "border-top-color",
                    "right" => "border-right-color",
                    "bottom" => "border-bottom-color",
                    _ => "border-left-color",
                },
            ]
        })
        .collect();
    match name {
        "padding" => Some(vec![
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ]),
        "margin" => Some(vec![
            "margin-top",
            "margin-right",
            "margin-bottom",
            "margin-left",
        ]),
        "inset" => Some(vec!["top", "right", "bottom", "left"]),
        "padding-inline" => Some(vec!["padding-inline-start", "padding-inline-end"]),
        "padding-block" => Some(vec!["padding-block-start", "padding-block-end"]),
        "margin-inline" => Some(vec!["margin-inline-start", "margin-inline-end"]),
        "margin-block" => Some(vec!["margin-block-start", "margin-block-end"]),
        "inset-inline" => Some(vec!["inset-inline-start", "inset-inline-end"]),
        "inset-block" => Some(vec!["inset-block-start", "inset-block-end"]),
        "gap" | "grid-gap" => Some(vec!["row-gap", "column-gap"]),
        "columns" => Some(vec!["column-width", "column-count"]),
        "text-wrap" => Some(vec!["text-wrap-mode", "text-wrap-style"]),
        "page-break-inside" | "-webkit-column-break-inside" => Some(vec!["break-inside"]),
        "list-style" => Some(vec![
            "list-style-type",
            "list-style-position",
            "list-style-image",
        ]),
        "container" => Some(vec!["container-name", "container-type"]),
        "overflow" => Some(vec!["overflow-x", "overflow-y"]),
        // SVG 2 §13.7.2: `marker` sets the three marker longhands to one value.
        "marker" => Some(vec!["marker-start", "marker-mid", "marker-end"]),
        "border-radius" => Some(vec![
            "border-top-left-radius",
            "border-top-right-radius",
            "border-bottom-right-radius",
            "border-bottom-left-radius",
        ]),
        "border-inline-width" => Some(vec!["border-inline-start-width", "border-inline-end-width"]),
        "border-block-width" => Some(vec!["border-block-start-width", "border-block-end-width"]),
        "border-inline-style" => Some(vec!["border-inline-start-style", "border-inline-end-style"]),
        "border-block-style" => Some(vec!["border-block-start-style", "border-block-end-style"]),
        "border-inline-color" => Some(vec!["border-inline-start-color", "border-inline-end-color"]),
        "border-block-color" => Some(vec!["border-block-start-color", "border-block-end-color"]),
        "border-inline-start" => Some(vec![
            "border-inline-start-width",
            "border-inline-start-style",
            "border-inline-start-color",
        ]),
        "border-inline-end" => Some(vec![
            "border-inline-end-width",
            "border-inline-end-style",
            "border-inline-end-color",
        ]),
        "border-block-start" => Some(vec![
            "border-block-start-width",
            "border-block-start-style",
            "border-block-start-color",
        ]),
        "border-block-end" => Some(vec![
            "border-block-end-width",
            "border-block-end-style",
            "border-block-end-color",
        ]),
        "border-inline" => Some(vec![
            "border-inline-start-width",
            "border-inline-start-style",
            "border-inline-start-color",
            "border-inline-end-width",
            "border-inline-end-style",
            "border-inline-end-color",
        ]),
        "border-block" => Some(vec![
            "border-block-start-width",
            "border-block-start-style",
            "border-block-start-color",
            "border-block-end-width",
            "border-block-end-style",
            "border-block-end-color",
        ]),
        "border-width" => Some(vec![
            "border-top-width",
            "border-right-width",
            "border-bottom-width",
            "border-left-width",
        ]),
        "border-style" => Some(vec![
            "border-top-style",
            "border-right-style",
            "border-bottom-style",
            "border-left-style",
        ]),
        "border-color" => Some(vec![
            "border-top-color",
            "border-right-color",
            "border-bottom-color",
            "border-left-color",
        ]),
        // CSS Backgrounds 3 §4.4: `border` also resets every border-image longhand.
        "border" => Some(
            border_sides
                .into_iter()
                .chain(crate::border_image::LONGHANDS.map(|(name, _)| name))
                .collect(),
        ),
        "border-top" => Some(vec![
            "border-top-width",
            "border-top-style",
            "border-top-color",
        ]),
        "border-right" => Some(vec![
            "border-right-width",
            "border-right-style",
            "border-right-color",
        ]),
        "border-bottom" => Some(vec![
            "border-bottom-width",
            "border-bottom-style",
            "border-bottom-color",
        ]),
        "border-left" => Some(vec![
            "border-left-width",
            "border-left-style",
            "border-left-color",
        ]),
        "outline" => Some(vec!["outline-width", "outline-style", "outline-color"]),
        "flex" => Some(vec!["flex-grow", "flex-shrink", "flex-basis"]),
        "flex-flow" => Some(vec!["flex-direction", "flex-wrap"]),
        "place-items" => Some(vec!["align-items", "justify-items"]),
        "place-self" => Some(vec!["align-self", "justify-self"]),
        "place-content" => Some(vec!["align-content", "justify-content"]),
        "font" => Some(vec![
            "font-style",
            "font-variant-caps",
            "font-weight",
            "font-width",
            "font-size",
            "line-height",
            "font-family",
            "font-feature-settings",
            "font-kerning",
            "font-language-override",
            "font-optical-sizing",
            "font-size-adjust",
            "font-variant-alternates",
            "font-variant-east-asian",
            "font-variant-emoji",
            "font-variant-ligatures",
            "font-variant-numeric",
            "font-variant-position",
            "font-variation-settings",
        ]),
        "font-variant" => Some(vec![
            "font-variant-ligatures",
            "font-variant-caps",
            "font-variant-alternates",
            "font-variant-numeric",
            "font-variant-east-asian",
            "font-variant-position",
            "font-variant-emoji",
        ]),
        "text-decoration" => Some(vec![
            "text-decoration-line",
            "text-decoration-style",
            "text-decoration-color",
            "text-decoration-thickness",
        ]),
        "mask" => Some(crate::mask::LONGHANDS.to_vec()),
        "border-image" => Some(
            crate::border_image::LONGHANDS
                .map(|(name, _)| name)
                .to_vec(),
        ),
        "-webkit-mask-box-image" => {
            Some(crate::mask_border::LONGHANDS.map(|(name, _)| name).to_vec())
        }
        "background" => Some(vec![
            "background-color",
            "background-image",
            "background-position",
            "background-size",
            "background-repeat",
            "background-origin",
            "background-clip",
        ]),
        "grid" => Some(vec![
            "grid-template-columns",
            "grid-template-rows",
            "grid-template-areas",
            "grid-auto-flow",
            "grid-auto-columns",
            "grid-auto-rows",
        ]),
        "grid-template" => Some(vec![
            "grid-template-columns",
            "grid-template-rows",
            "grid-template-areas",
        ]),
        "grid-column" => Some(vec!["grid-column-start", "grid-column-end"]),
        "grid-row" => Some(vec!["grid-row-start", "grid-row-end"]),
        "grid-area" => Some(vec![
            "grid-row-start",
            "grid-column-start",
            "grid-row-end",
            "grid-column-end",
        ]),
        _ => crate::simple_shorthand::targets(name).map(<[_]>::to_vec),
    }
}
