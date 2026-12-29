//! Which computed values prove that the model lacks a declaration.
//!
//! A property is reported when Chrome exposes a non-default computed value while the
//! expanded model has no active declaration that can produce that value. Used sizes
//! (width/height/min/max sizes and flex-basis) are not audited: Chrome serializes their
//! used values, so almost every auto-sized element would look non-initial even without any
//! missing source declaration. Insets are left out for the same reason. CSSOM resolves them
//! to used offsets for rendered elements, so `0px` is reported even for the initial `auto`.

use crate::js;
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::LazyLock};

#[derive(Default)]
pub struct Property {
    pub model: &'static str,
    pub css: &'static str,
    initial: &'static [&'static str],
    inherited: bool,
    /// Other model properties whose declaration gives this one a value.
    covers: &'static [&'static str],
    current_color: bool,
}

const fn plain(
    model: &'static str,
    css: &'static str,
    initial: &'static [&'static str],
) -> Property {
    Property {
        model,
        css,
        initial,
        inherited: false,
        covers: &[],
        current_color: false,
    }
}

const fn inherited(
    model: &'static str,
    css: &'static str,
    initial: &'static [&'static str],
) -> Property {
    Property {
        inherited: true,
        ..plain(model, css, initial)
    }
}

const fn covered(
    model: &'static str,
    css: &'static str,
    initial: &'static [&'static str],
    covers: &'static [&'static str],
) -> Property {
    Property {
        covers,
        ..plain(model, css, initial)
    }
}

const fn border_color(name: &'static str) -> Property {
    Property {
        current_color: true,
        ..covered(name, name, &[], &["borderColor"])
    }
}

const fn radius(name: &'static str) -> Property {
    covered(name, name, &["0px"], &["borderRadius"])
}

/// In the order of the report rows.
pub static PROPERTIES: &[Property] = &[
    plain("display", "display", &["inline"]),
    plain("position", "position", &["static"]),
    plain("zIndex", "zIndex", &["auto"]),
    plain("boxSizing", "boxSizing", &["content-box"]),
    plain("order", "order", &["0"]),
    plain("direction", "flexDirection", &["row"]),
    plain("wrap", "flexWrap", &["nowrap"]),
    plain("grow", "flexGrow", &["0"]),
    plain("shrink", "flexShrink", &["1"]),
    plain("alignItems", "alignItems", &["normal"]),
    plain("justifyContent", "justifyContent", &["normal"]),
    plain("alignContent", "alignContent", &["normal"]),
    plain("alignSelf", "alignSelf", &["auto"]),
    plain("justifyItems", "justifyItems", &["normal"]),
    plain("justifySelf", "justifySelf", &["auto"]),
    covered("rowGap", "rowGap", &["normal"], &["gap"]),
    covered("columnGap", "columnGap", &["normal"], &["gap"]),
    plain("paddingTop", "paddingTop", &["0px"]),
    plain("paddingBottom", "paddingBottom", &["0px"]),
    plain("paddingStart", "paddingLeft", &["0px"]),
    plain("paddingEnd", "paddingRight", &["0px"]),
    plain("marginTop", "marginTop", &["0px"]),
    plain("marginBottom", "marginBottom", &["0px"]),
    plain("marginStart", "marginLeft", &["0px"]),
    plain("marginEnd", "marginRight", &["0px"]),
    covered(
        "gridTemplateColumns",
        "gridTemplateColumns",
        &["none"],
        &["gridColumnMinimum"],
    ),
    plain("gridTemplateRows", "gridTemplateRows", &["none"]),
    plain("gridAutoFlow", "gridAutoFlow", &["row"]),
    plain("gridAutoColumns", "gridAutoColumns", &["auto"]),
    plain("gridAutoRows", "gridAutoRows", &["auto"]),
    plain("gridColumnStart", "gridColumnStart", &["auto"]),
    plain("gridRowStart", "gridRowStart", &["auto"]),
    inherited("color", "color", &["rgb(0, 0, 0)"]),
    plain(
        "background",
        "backgroundColor",
        &["transparent", "rgba(0, 0, 0, 0)"],
    ),
    plain("backgroundClip", "backgroundClip", &["border-box"]),
    plain("opacity", "opacity", &["1"]),
    inherited("visibility", "visibility", &["visible"]),
    inherited("fontFamily", "fontFamily", &[]),
    inherited("fontSize", "fontSize", &["16px"]),
    inherited("fontWeight", "fontWeight", &["400", "normal"]),
    inherited("fontStyle", "fontStyle", &["normal"]),
    inherited("lineHeight", "lineHeight", &["normal"]),
    inherited("letterSpacing", "letterSpacing", &["normal"]),
    inherited("textAlign", "textAlign", &["start"]),
    plain("textDecorationLine", "textDecorationLine", &["none"]),
    inherited("borderCollapse", "borderCollapse", &["separate"]),
    plain("verticalAlign", "verticalAlign", &["baseline"]),
    inherited("textTransform", "textTransform", &["none"]),
    inherited("whiteSpace", "whiteSpace", &["normal"]),
    plain("overflowX", "overflowX", &["visible"]),
    plain("overflowY", "overflowY", &["visible"]),
    inherited("writingDirection", "direction", &["ltr"]),
    covered(
        "boxShadow",
        "boxShadow",
        &["none"],
        &[
            "shadowX",
            "shadowY",
            "shadowBlur",
            "shadowSpread",
            "shadowColor",
        ],
    ),
    plain("isolation", "isolation", &["auto"]),
    plain("appearance", "appearance", &["none"]),
    covered(
        "borderTopWidth",
        "borderTopWidth",
        &["0px"],
        &["borderWidth"],
    ),
    covered(
        "borderRightWidth",
        "borderRightWidth",
        &["0px"],
        &["borderWidth"],
    ),
    covered(
        "borderBottomWidth",
        "borderBottomWidth",
        &["0px"],
        &["borderWidth"],
    ),
    covered(
        "borderLeftWidth",
        "borderLeftWidth",
        &["0px"],
        &["borderWidth"],
    ),
    covered(
        "borderTopStyle",
        "borderTopStyle",
        &["none"],
        &["borderStyle"],
    ),
    covered(
        "borderRightStyle",
        "borderRightStyle",
        &["none"],
        &["borderStyle"],
    ),
    covered(
        "borderBottomStyle",
        "borderBottomStyle",
        &["none"],
        &["borderStyle"],
    ),
    covered(
        "borderLeftStyle",
        "borderLeftStyle",
        &["none"],
        &["borderStyle"],
    ),
    border_color("borderTopColor"),
    border_color("borderRightColor"),
    border_color("borderBottomColor"),
    border_color("borderLeftColor"),
    radius("borderTopLeftRadius"),
    radius("borderTopRightRadius"),
    radius("borderBottomRightRadius"),
    radius("borderBottomLeftRadius"),
];

fn compact(value: &str) -> String {
    js::without_spaces(value).to_lowercase()
}

fn px(value: &str) -> Option<f64> {
    static PX: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)^(-?[0-9.]+)px$").ok());
    let found = PX.as_ref()?.captures(js::trim(value))?;
    Some(js::parse_float(&found[1]))
}

fn rgb(value: &str) -> Option<[f64; 4]> {
    static RGB: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(?i)^rgba?\(([^)]*)\)$").ok());
    let found = RGB.as_ref()?.captures(js::trim(value))?;
    let parts: Vec<_> = found[1]
        .split(|c| js::is_space(c) || matches!(c, ',' | '/'))
        .filter(|part| !part.is_empty())
        .map(js::parse_float)
        .collect();
    let [r, g, b, rest @ ..] = parts.as_slice() else {
        return None;
    };
    [r, g, b]
        .iter()
        .all(|channel| channel.is_finite())
        .then_some([*r, *g, *b, rest.first().copied().unwrap_or(1.)])
}

fn css_values_equal(left: &str, right: &str) -> bool {
    let compacted = [compact(left), compact(right)];
    if compacted[0] == compacted[1] {
        return true;
    }
    if let (Some(left), Some(right)) = (px(left), px(right)) {
        return (left - right).abs() <= 0.51;
    }
    let color = |value: &str, compacted: &str| {
        rgb(if compacted == "transparent" {
            "rgba(0,0,0,0)"
        } else {
            value
        })
    };
    if let (Some(left), Some(right)) = (color(left, &compacted[0]), color(right, &compacted[1])) {
        return (0..3).all(|at| (left[at] - right[at]).abs() <= 1.)
            && (left[3] - right[3]).abs() <= 0.02;
    }
    matches!(
        [compacted[0].as_str(), compacted[1].as_str()],
        ["normal", "400"] | ["400", "normal"]
    )
}

impl Property {
    pub fn declared_by(&self, active: &BTreeSet<&str>) -> bool {
        active.contains(self.model) || self.covers.iter().any(|name| active.contains(name))
    }

    pub fn is_default(&self, value: &str, parent: Option<&str>, color: Option<&str>) -> bool {
        if let (true, Some(parent)) = (self.inherited, parent.filter(|value| !value.is_empty())) {
            return css_values_equal(value, parent);
        }
        if self.current_color {
            return color.is_some_and(|color| !color.is_empty() && css_values_equal(value, color));
        }
        self.initial
            .iter()
            .any(|initial| css_values_equal(value, initial))
    }

    /// The default as the report states it.
    pub fn initial(&self) -> Option<Value> {
        match self.initial {
            [] => self.current_color.then(|| json!("currentColor")),
            [one] => Some(json!(one)),
            several => Some(json!(several)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(model: &str) -> &'static Property {
        PROPERTIES
            .iter()
            .find(|entry| entry.model == model)
            .expect("audited property")
    }

    #[test]
    fn lengths_transparent_colors_and_font_weight_aliases_compare() {
        assert!(css_values_equal("16px", "16.4px"));
        assert!(!css_values_equal("16px", "17px"));
        assert!(css_values_equal("transparent", "rgba(0, 0, 0, 0)"));
        assert!(css_values_equal("normal", "400"));
        assert!(css_values_equal("RGB(1 2 3 / 1)", "rgb(2, 2, 3)"));
        assert!(!css_values_equal("rgb(1, 2, 3)", "rgb(3, 2, 3)"));
    }

    #[test]
    fn inherited_values_are_default_and_shorthands_cover() {
        let color = property("color");
        assert!(color.is_default("rgb(9, 9, 9)", Some("rgb(9, 9, 9)"), None));
        assert!(!color.is_default("rgb(9, 9, 9)", Some("rgb(1, 1, 1)"), None));
        assert!(color.is_default("rgb(0, 0, 0)", None, None));
        let gap = property("rowGap");
        assert!(gap.declared_by(&BTreeSet::from(["gap"])));
        assert!(!gap.declared_by(&BTreeSet::from(["columnGap"])));
    }

    #[test]
    fn border_colors_default_to_the_text_color() {
        let border = property("borderTopColor");
        assert!(border.is_default("rgb(20, 20, 20)", None, Some("rgb(20, 20, 20)")));
        assert!(!border.is_default("rgb(20, 20, 20)", None, Some("rgb(30, 30, 30)")));
        assert_eq!(border.initial(), Some(json!("currentColor")));
        assert_eq!(
            property("fontWeight").initial(),
            Some(json!(["400", "normal"]))
        );
        assert_eq!(property("fontFamily").initial(), None);
    }
}
