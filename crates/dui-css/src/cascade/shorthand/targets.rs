//! The longhands every shorthand writes.

type Longhands = &'static [&'static str];

pub(in crate::cascade) fn shorthand_targets(name: &str) -> Option<Vec<&'static str>> {
    let own = scroll_axis(name)
        .map(|sides| sides.as_slice())
        .or_else(|| spacing(name))
        .or_else(|| border(name))
        .or_else(|| logical_border(name))
        .or_else(|| layout(name))
        .or_else(|| text(name));
    if let Some(longhands) = own {
        return Some(longhands.to_vec());
    }
    let border_image = crate::border_image::LONGHANDS.map(|(name, _)| name);
    match name {
        // CSS Backgrounds 3 §4.4: `border` also resets every border-image longhand.
        "border" => Some(BORDER_SIDES.into_iter().chain(border_image).collect()),
        "border-image" => Some(border_image.to_vec()),
        "mask" => Some(crate::mask::LONGHANDS.to_vec()),
        // Blink exposes overlapping legacy setters for the two components.
        "perspective-origin" => Some(vec![
            "-webkit-perspective-origin-x",
            "-webkit-perspective-origin-y",
        ]),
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
        _ => crate::simple_shorthand::targets(name).map(<[_]>::to_vec),
    }
}

const BORDER_SIDES: [&str; 12] = [
    "border-top-width",
    "border-top-style",
    "border-top-color",
    "border-right-width",
    "border-right-style",
    "border-right-color",
    "border-bottom-width",
    "border-bottom-style",
    "border-bottom-color",
    "border-left-width",
    "border-left-style",
    "border-left-color",
];

/// CSS Scroll Snap §6. Keep the two sides logical until the element's
/// writing mode and direction determine the physical winners.
pub(super) fn scroll_axis(name: &str) -> Option<&'static [&'static str; 2]> {
    match name {
        "scroll-margin-block" => Some(&["scroll-margin-block-start", "scroll-margin-block-end"]),
        "scroll-margin-inline" => Some(&["scroll-margin-inline-start", "scroll-margin-inline-end"]),
        "scroll-padding-block" => Some(&["scroll-padding-block-start", "scroll-padding-block-end"]),
        "scroll-padding-inline" => {
            Some(&["scroll-padding-inline-start", "scroll-padding-inline-end"])
        }
        _ => None,
    }
}

/// Padding, margins, insets, and what a box does with its contents.
fn spacing(name: &str) -> Option<Longhands> {
    Some(match name {
        "padding" => &[
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ],
        "margin" => &["margin-top", "margin-right", "margin-bottom", "margin-left"],
        "inset" => &["top", "right", "bottom", "left"],
        "padding-inline" => &["padding-inline-start", "padding-inline-end"],
        "padding-block" => &["padding-block-start", "padding-block-end"],
        "margin-inline" => &["margin-inline-start", "margin-inline-end"],
        "margin-block" => &["margin-block-start", "margin-block-end"],
        "inset-inline" => &["inset-inline-start", "inset-inline-end"],
        "inset-block" => &["inset-block-start", "inset-block-end"],
        "container" => &["container-name", "container-type"],
        "overflow" => &["overflow-x", "overflow-y"],
        _ => return None,
    })
}

/// The physical borders and the outline.
fn border(name: &str) -> Option<Longhands> {
    Some(match name {
        "border-width" => &[
            "border-top-width",
            "border-right-width",
            "border-bottom-width",
            "border-left-width",
        ],
        "border-style" => &[
            "border-top-style",
            "border-right-style",
            "border-bottom-style",
            "border-left-style",
        ],
        "border-color" => &[
            "border-top-color",
            "border-right-color",
            "border-bottom-color",
            "border-left-color",
        ],
        "border-top" => &["border-top-width", "border-top-style", "border-top-color"],
        "border-right" => &[
            "border-right-width",
            "border-right-style",
            "border-right-color",
        ],
        "border-bottom" => &[
            "border-bottom-width",
            "border-bottom-style",
            "border-bottom-color",
        ],
        "border-left" => &[
            "border-left-width",
            "border-left-style",
            "border-left-color",
        ],
        "outline" => &["outline-width", "outline-style", "outline-color"],
        _ => return None,
    })
}

/// The borders of the inline and the block axis.
fn logical_border(name: &str) -> Option<Longhands> {
    Some(match name {
        "border-inline-width" => &["border-inline-start-width", "border-inline-end-width"],
        "border-block-width" => &["border-block-start-width", "border-block-end-width"],
        "border-inline-style" => &["border-inline-start-style", "border-inline-end-style"],
        "border-block-style" => &["border-block-start-style", "border-block-end-style"],
        "border-inline-color" => &["border-inline-start-color", "border-inline-end-color"],
        "border-block-color" => &["border-block-start-color", "border-block-end-color"],
        "border-inline-start" => &[
            "border-inline-start-width",
            "border-inline-start-style",
            "border-inline-start-color",
        ],
        "border-inline-end" => &[
            "border-inline-end-width",
            "border-inline-end-style",
            "border-inline-end-color",
        ],
        "border-block-start" => &[
            "border-block-start-width",
            "border-block-start-style",
            "border-block-start-color",
        ],
        "border-block-end" => &[
            "border-block-end-width",
            "border-block-end-style",
            "border-block-end-color",
        ],
        "border-inline" => &[
            "border-inline-start-width",
            "border-inline-start-style",
            "border-inline-start-color",
            "border-inline-end-width",
            "border-inline-end-style",
            "border-inline-end-color",
        ],
        "border-block" => &[
            "border-block-start-width",
            "border-block-start-style",
            "border-block-start-color",
            "border-block-end-width",
            "border-block-end-style",
            "border-block-end-color",
        ],
        _ => return None,
    })
}

/// Flex, grid, alignment and gaps.
fn layout(name: &str) -> Option<Longhands> {
    Some(match name {
        "gap" | "grid-gap" => &["row-gap", "column-gap"],
        "flex" => &["flex-grow", "flex-shrink", "flex-basis"],
        "flex-flow" => &["flex-direction", "flex-wrap"],
        "place-items" => &["align-items", "justify-items"],
        "place-self" => &["align-self", "justify-self"],
        "place-content" => &["align-content", "justify-content"],
        "grid" => &[
            "grid-template-columns",
            "grid-template-rows",
            "grid-template-areas",
            "grid-auto-flow",
            "grid-auto-columns",
            "grid-auto-rows",
        ],
        "grid-template" => &[
            "grid-template-columns",
            "grid-template-rows",
            "grid-template-areas",
        ],
        "grid-column" => &["grid-column-start", "grid-column-end"],
        "grid-row" => &["grid-row-start", "grid-row-end"],
        "grid-area" => &[
            "grid-row-start",
            "grid-column-start",
            "grid-row-end",
            "grid-column-end",
        ],
        _ => return None,
    })
}

/// Fonts, lines, lists, columns and markers.
fn text(name: &str) -> Option<Longhands> {
    Some(match name {
        "columns" => &["column-width", "column-count"],
        "text-wrap" => &["text-wrap-mode", "text-wrap-style"],
        "page-break-inside" | "-webkit-column-break-inside" => &["break-inside"],
        "list-style" => &["list-style-type", "list-style-position", "list-style-image"],
        // SVG 2 §13.7.2: `marker` sets the three marker longhands to one value.
        "marker" => &["marker-start", "marker-mid", "marker-end"],
        "font" => &[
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
        ],
        "font-variant" => &[
            "font-variant-ligatures",
            "font-variant-caps",
            "font-variant-alternates",
            "font-variant-numeric",
            "font-variant-east-asian",
            "font-variant-position",
            "font-variant-emoji",
        ],
        "text-decoration" => &[
            "text-decoration-line",
            "text-decoration-style",
            "text-decoration-color",
            "text-decoration-thickness",
        ],
        _ => return None,
    })
}
