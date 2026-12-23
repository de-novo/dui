//! Which SVG elements are never rendered and which only group others.

use dui_core::source_model as sm;

/// SVG 2 §3.5 / §5.4 never-rendered elements (and their descendants) always produce an
/// empty `(0, 0, 0, 0)` client rectangle and never contribute to a container's bbox.
pub(super) fn svg_never_rendered(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "defs"
            | "title"
            | "desc"
            | "metadata"
            | "symbol"
            | "marker"
            | "pattern"
            | "clippath"
            | "mask"
            | "lineargradient"
            | "radialgradient"
            | "stop"
            | "filter"
            | "feblend"
            | "fecolormatrix"
            | "fecomponenttransfer"
            | "fecomposite"
            | "feconvolvematrix"
            | "fediffuselighting"
            | "fedisplacementmap"
            | "fedistantlight"
            | "fedropshadow"
            | "feflood"
            | "fefunca"
            | "fefuncb"
            | "fefuncg"
            | "fefuncr"
            | "fegaussianblur"
            | "feimage"
            | "femerge"
            | "femergenode"
            | "femorphology"
            | "feoffset"
            | "fepointlight"
            | "fespecularlighting"
            | "fespotlight"
            | "fetile"
            | "feturbulence"
            | "script"
            | "style"
            | "view"
            | "cursor"
            | "hatch"
            | "hatchpath"
            | "meshgradient"
            | "solidcolor"
            | "animate"
            | "animatemotion"
            | "animatetransform"
            | "mpath"
            | "set"
            | "discard"
    )
}

pub(super) fn svg_container(tag: &str) -> bool {
    matches!(tag.to_ascii_lowercase().as_str(), "g" | "a" | "svg")
}

pub(super) fn svg_element_display_none(element: &sm::Element) -> Result<bool, String> {
    if element.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Display && declaration.when.is_some()
    }) {
        return Err("SVG display is conditional".to_owned());
    }
    if element
        .unresolved_style
        .iter()
        .any(|entry| entry.css_property.as_deref() == Some("display"))
    {
        return Err("SVG display is unproven".to_owned());
    }
    let Some(declaration) = element
        .style
        .iter()
        .rfind(|declaration| declaration.property == sm::StyleProperty::Display)
    else {
        return Ok(false);
    };
    if let sm::StyleValue::Keyword { value } = &declaration.value {
        Ok(value.eq_ignore_ascii_case("none"))
    } else if let sm::StyleValue::Unresolved { reason, .. } = &declaration.value {
        Err(format!("SVG display is unproven ({reason})"))
    } else {
        Err("SVG display value is unsupported".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::svg_never_rendered;

    #[test]
    fn svg_never_rendered_covers_svg2_non_rendering_tags() {
        for tag in [
            "defs",
            "title",
            "desc",
            "metadata",
            "symbol",
            "marker",
            "pattern",
            "clipPath",
            "mask",
            "linearGradient",
            "radialGradient",
            "stop",
            "filter",
            "feGaussianBlur",
            "feOffset",
            "script",
            "style",
            "view",
            "animate",
            "animateTransform",
        ] {
            assert!(svg_never_rendered(tag), "{tag} should be never-rendered");
        }
        for rendered in [
            "svg", "g", "a", "rect", "circle", "ellipse", "line", "polyline", "polygon", "path",
            "image",
        ] {
            assert!(
                !svg_never_rendered(rendered),
                "{rendered} should be rendered"
            );
        }
    }
}
