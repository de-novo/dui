//! The fonts a family name stands for, on this platform.

use super::{
    style_values::{keyword, length_px_value, number},
    text_font,
};
use dui_layout::font_matching::{WEB_FALLBACK, web_families};
use gpui::{Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, WindowTextSystem, px};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::Arc,
};

pub(super) fn platform_sans() -> &'static str {
    if crate::installed_fonts::web_fonts() {
        WEB_FALLBACK
    } else {
        ".SystemUIFont"
    }
}

/// Whether a family name in small letters stands for the font of the system.
fn is_system_font(name: &str) -> bool {
    matches!(
        name,
        "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif"
    )
}

/// Whether a family list names the font of the system.
pub(super) fn names_system_font(stack: &str) -> bool {
    super::generic_family::chrome_family_stack(stack)
        .split(',')
        .any(|name| is_system_font(&name.trim().to_ascii_lowercase()))
}

pub(super) fn shared_family_names(stack: &str, web: bool) -> Vec<String> {
    let mut families = Vec::new();
    if crate::installed_fonts::web_fonts() {
        for family in web_families(stack.split(',')) {
            let name = family.name();
            let alias = if name.eq_ignore_ascii_case(dui_layout::font_matching::WEB_MONO) {
                crate::page_fonts::mono::alias()
            } else {
                None
            };
            let name = alias.as_deref().unwrap_or(name);
            if !families.iter().any(|known| known == name) {
                families.push(name.to_owned());
            }
        }
        if families.is_empty() || (web && !families.iter().any(|f| f == WEB_FALLBACK)) {
            families.push(WEB_FALLBACK.to_owned());
        }
        return families;
    }
    let stack = &super::generic_family::chrome_family_stack(stack);
    let (sans, serif, mono) = ("Arial", "Times New Roman", "Menlo");
    for raw in stack.split(',') {
        let name = raw.trim().trim_matches('"').trim_matches('\'');
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let mapped = match lower.as_str() {
            system if is_system_font(system) => platform_sans().to_owned(),
            "sans-serif" => sans.to_owned(),
            "ui-monospace" | "sf mono" | ".sf ns mono" | "monospace" => mono.to_owned(),
            "serif" | "ui-serif" => serif.to_owned(),
            _ => name.to_owned(),
        };
        if !families.iter().any(|family: &String| family == &mapped) {
            families.push(mapped);
        }
    }
    // A browser ends every list with its standard font.
    if web {
        if !families.iter().any(|family| family == serif) {
            families.push(serif.to_owned());
        }
    } else if families.is_empty() {
        families.push(sans.to_owned());
    }
    families
}

/// A family list as installed names for SVG text, the way the box painter's text reads it.
pub(crate) fn svg_font_family(stack: &str) -> String {
    shared_family_names(stack, true)
        .iter()
        .map(|name| format!("'{}'", name.replace('\'', "")))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The text styles an inline drawing hands on to its text.
pub(super) fn svg_text(values: &BTreeMap<String, crate::RValue>) -> crate::inline_svg::RootText {
    let length = |name| length_px_value(values, name).map(|px| px.to_string());
    [
        (
            "font-family",
            keyword(values, "fontFamily").map(svg_font_family),
        ),
        ("font-size", length("fontSize")),
        (
            "font-weight",
            number(values, "fontWeight").map(|weight| weight.to_string()),
        ),
        (
            "font-style",
            keyword(values, "fontStyle").map(str::to_owned),
        ),
        ("letter-spacing", length("letterSpacing")),
        ("word-spacing", length("wordSpacing")),
    ]
    .into_iter()
    .filter_map(|(name, value)| Some((name, value?)))
    .collect()
}

/// The installed family a generic family name (or, for `""`, the browser's standard font)
/// is drawn in, as the box painter's text draws it.
pub(crate) fn generic_family(name: &str) -> String {
    shared_family_names(name, true)
        .into_iter()
        .next()
        .unwrap_or_else(|| {
            if crate::installed_fonts::web_fonts() {
                WEB_FALLBACK
            } else {
                "Arial"
            }
            .to_owned()
        })
}

const WEB_FALLBACKS: &[&str] = &[WEB_FALLBACK, "Droid Sans Fallback"];
const PLATFORM_TEXT_FALLBACKS: &[&str] = &[
    ".SystemUIFont",
    "Helvetica",
    "Arial",
    "Apple SD Gothic Neo",
    "AppleGothic",
    "Hiragino Sans",
    "Hiragino Sans GB",
    "Arial Unicode MS",
    "Apple Color Emoji",
    "Menlo",
    "Times New Roman",
];

pub(super) fn shared_text_families(stack: &str, web: bool) -> Vec<String> {
    let mut families = shared_family_names(stack, web);
    // CSS Fonts 4 §5.3: after the list the browser asks the system for a font that has the
    // character and suits the first one, such as a Korean serif next to Times. The font
    // system does the same for text it is given in the first font.
    if web && !crate::installed_fonts::web_fonts() {
        return families;
    }
    for fallback in if crate::installed_fonts::web_fonts() {
        WEB_FALLBACKS
    } else {
        PLATFORM_TEXT_FALLBACKS
    } {
        if !families.iter().any(|family| family == fallback) {
            families.push((*fallback).to_owned());
        }
    }
    families
}

pub(super) fn exact_gpui_font(family: &str, weight: f64, italic: bool) -> Font {
    Font {
        family: family.to_owned().into(),
        features: Default::default(),
        fallbacks: None,
        weight: FontWeight(weight as f32),
        style: if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
    }
}

pub(super) fn cascading_gpui_font(
    family: &str,
    weight: f64,
    italic: bool,
    families: &[String],
    variant_numeric: Option<&str>,
) -> Font {
    let mut font = exact_gpui_font(family, weight, italic);
    if variant_numeric == Some("tabular-nums") {
        font.features = FontFeatures(Arc::new(vec![("tnum".to_owned(), 1)]));
    }
    let fallbacks = families
        .iter()
        .filter(|candidate| *candidate != family)
        .cloned()
        .collect::<Vec<_>>();
    if !fallbacks.is_empty() {
        font.fallbacks = Some(FontFallbacks::from_fonts(fallbacks));
    }
    font
}

thread_local! {
    static FONT_FAMILY_NAMES: RefCell<Option<Rc<BTreeSet<String>>>> = const { RefCell::new(None) };
    static FONT_SUPPORT: RefCell<BTreeMap<(String, u32, bool, char), bool>> = const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn family_is_available(text_system: &WindowTextSystem, family: &str) -> bool {
    FONT_FAMILY_NAMES.with(|slot| {
        let names = {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                let names = text_system
                    .all_font_names()
                    .into_iter()
                    .map(|name| name.to_ascii_lowercase())
                    .collect::<BTreeSet<_>>();
                *slot = Some(Rc::new(names));
            }
            slot.as_ref().cloned()
        };
        names.is_some_and(|names| names.contains(&family.to_ascii_lowercase()))
    }) || text_font::resolves(text_system, family)
}

pub(super) fn font_supports_char(
    text_system: &WindowTextSystem,
    family: &str,
    weight: f64,
    italic: bool,
    character: char,
) -> bool {
    if !family_is_available(text_system, family) {
        return false;
    }
    let key = (
        family.to_ascii_lowercase(),
        (weight as f32).to_bits(),
        italic,
        character,
    );
    FONT_SUPPORT.with(|cache| {
        if let Some(supported) = cache.borrow().get(&key) {
            return *supported;
        }
        let font = exact_gpui_font(family, weight, italic);
        let supported = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let font_id = text_system.resolve_font(&font);
            text_system.advance(font_id, px(16.0), character).is_ok()
        }))
        .unwrap_or(false);
        cache.borrow_mut().insert(key, supported);
        supported
    })
}

#[cfg(test)]
mod tests {
    use super::{generic_family, shared_family_names, svg_font_family};
    use crate::{RenderEnv, serialized_inline_svg_in_box};

    #[test]
    #[cfg(not(target_family = "wasm"))]
    fn generic_families_are_the_fonts_chrome_draws() {
        // Chrome draws `system-ui` in the platform UI font, the generic `sans-serif` in
        // Arial, and text without an installed family in Times New Roman.
        assert_eq!(shared_family_names("system-ui", false), [".SystemUIFont"]);
        assert_eq!(
            shared_family_names("-apple-system, system-ui, sans-serif", false),
            [".SystemUIFont", "Arial"]
        );
        assert_eq!(shared_family_names("", false), ["Arial"]);
        assert_eq!(
            shared_family_names("Nonexistent", true),
            ["Nonexistent", "Times New Roman"]
        );
        // Chrome 1260 knows none of these names and draws its standard font: 237.03px for
        // "Hamburgefonstiv 0123 WMil" at 20px, as in Times New Roman.
        for unknown in ["-apple-system", "ui-monospace", "ui-sans-serif", "SF Mono"] {
            let families = shared_family_names(unknown, true);
            assert_eq!(families, ["Times New Roman"], "{unknown}");
        }
        assert_eq!(shared_family_names("", true), ["Times New Roman"]);
        assert_eq!(shared_family_names("serif", true), ["Times New Roman"]);
    }

    /// SVG text in Chrome inherits the page's family: `Arial` text in an inline SVG measured
    /// 80.06px wide where the standard Times measured 77.23px.
    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn svg_text_takes_the_families_of_the_page() {
        assert_eq!(svg_font_family("Arial"), "'Arial', 'Times New Roman'");
        assert_eq!(generic_family("sans-serif"), "Arial");
        assert_eq!(generic_family(""), "Times New Roman");
        let node = serde_json::json!({"kind": "element", "id": "s", "tag": "svg",
            "props": {}, "style": [], "children": [], "location": {}});
        let svg = serialized_inline_svg_in_box(
            &node,
            None,
            &RenderEnv::default(),
            (None, vec![("font-family", svg_font_family("Arial"))]),
        )
        .expect("serialize");
        assert!(
            svg.contains(r#"font-family="'Arial', 'Times New Roman'""#),
            "{svg}"
        );
    }
}
