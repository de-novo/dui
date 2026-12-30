//! The texts that a script gives to `new FontFace()` (CSS Font Loading 3 §2, CSS Fonts 4 §4).
use super::missing;
use super::value::Answer;
use dui_css::font_src::{FontSrc, parse_font_src, split_src_list};
use dui_css::grammar::{GrammarVerdict, validate_text, validate_value};
use dui_css::parse_font;

const SOURCE: &str = "local( [ <string> | <custom-ident>+ ] ) | \
    <url> [ format( [ <string> | <custom-ident> ] ) ]? [ tech( <custom-ident># ) ]?";

/// The sources a browser keeps. It drops each entry that is not valid. None left is an error of
/// the page.
pub fn sources(text: &str) -> Answer<Vec<FontSrc>> {
    let mut kept = Vec::new();
    for entry in split_src_list(text) {
        match validate_text(SOURCE, &entry) {
            GrammarVerdict::Valid => kept.extend(parse_font_src(&entry)),
            GrammarVerdict::Invalid => {}
            GrammarVerdict::Unknown => return missing(&format!("source of a font: {entry}")),
        }
    }
    Ok(kept)
}

/// The text of a descriptor, or `None` for a value its grammar does not have.
pub fn descriptor(grammar: &str, value: &str) -> Answer<Option<String>> {
    match validate_text(grammar, value) {
        GrammarVerdict::Invalid => Ok(None),
        // Strings have a form of their own.
        GrammarVerdict::Valid if !value.contains(['"', '\'', '/']) => {
            let words: Vec<_> = value.split_ascii_whitespace().collect();
            Ok(Some(words.join(" ").to_ascii_lowercase()))
        }
        _ => missing(&format!("descriptor of a font: {value}")),
    }
}

fn is_wide(word: &str) -> bool {
    let all = "inherit initial unset revert revert-layer";
    all.split(' ').any(|wide| wide == word)
}

/// The font that `check` and `load` of a set of fonts ask for: style, weight, width and the
/// families. No text at all is a font of the system. `None` is an error of the page.
pub fn wanted(value: &str) -> Answer<Option<Vec<String>>> {
    let lower = value.trim().to_ascii_lowercase();
    let system = "caption icon menu message-box small-caption status-bar";
    if system.split(' ').any(|word| word == lower) {
        return Ok(Some(Vec::new()));
    }
    if lower.is_empty()
        || lower.contains("var(")
        || is_wide(&lower)
        || validate_value("font", value) == GrammarVerdict::Invalid
    {
        return Ok(None);
    }
    let Some(parts) = parse_font(value) else {
        return missing(&format!("font for the text: {value}"));
    };
    let part = |name| (parts.iter().find(|part| part.0 == name)).map_or("", |part| &part.1);
    let families = part("font-family");
    if value.contains('\\') || families.contains(['(', '/']) {
        return missing(&format!("family of a font: {value}"));
    }
    let own = ["font-style", "font-weight", "font-width"];
    let mut all: Vec<_> = own.map(|name| part(name).to_ascii_lowercase()).into();
    for family in split_src_list(families) {
        if let Some(quote) = family.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            // The end of the text closes a string (CSS Syntax 3 §4.3.5).
            let inner = &family[1..];
            all.push(inner.strip_suffix(quote).unwrap_or(inner).to_owned());
        } else if is_wide(&family.to_ascii_lowercase()) {
            return Ok(None);
        } else {
            let words: Vec<_> = family.split_ascii_whitespace().collect();
            all.push(words.join(" "));
        }
    }
    Ok(Some(all))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(text: &str) -> Vec<String> {
        (sources(text).expect("known sources").into_iter())
            .map(|source| source.local.or(source.url).unwrap_or_default())
            .collect()
    }

    #[test]
    fn a_source_that_is_not_valid_goes_and_the_others_stay() {
        // Chrome 159.
        let two = "url(https://a.test/x.woff2) format('woff2'), url('b.ttf') format(truetype)";
        let found = sources(two).expect("two sources");
        assert_eq!(found[0].format.as_deref(), Some("woff2"));
        assert_eq!(found[1].format.as_deref(), Some("truetype"));
        assert_eq!(urls(two), ["https://a.test/x.woff2", "b.ttf"]);
        assert_eq!(urls("url(a),"), ["a"]);
        assert_eq!(urls("url(a), bad"), ["a"]);
        assert_eq!(urls("local(My Font), local('B')"), ["My Font", "B"]);
        for bad in [
            "",
            "bad",
            "url(a) format('woff2','x')",
            "x url(a)",
            "url(a) x",
        ] {
            assert!(urls(bad).is_empty(), "{bad}");
        }
        assert_eq!(
            sources("url(a) tech(variations, palettes)").expect("one source")[0].tech,
            ["variations", "palettes"]
        );
        assert!(sources("local(\\41)").is_err());
    }

    #[test]
    fn a_descriptor_has_a_value_of_its_grammar() {
        // Chrome 159.
        let read = |grammar, value| descriptor(grammar, value).expect("a known value");
        let weight = "<font-weight-absolute>{1,2} | auto";
        assert_eq!(read(weight, " 400 ").as_deref(), Some("400"));
        assert_eq!(read(weight, "Bold  700").as_deref(), Some("bold 700"));
        for bad in ["1001", "lighter", ""] {
            assert_eq!(read(weight, bad), None, "{bad}");
        }
        let display = "auto | block | swap | fallback | optional";
        assert_eq!(read(display, "SWAP").as_deref(), Some("swap"));
        assert_eq!(read(display, "none"), None);
        let style = "auto | normal | italic | oblique [ <angle [-90deg,90deg]>{1,2} ]?";
        assert_eq!(read(style, "Italic").as_deref(), Some("italic"));
        assert_eq!(
            read(style, "oblique 10deg").as_deref(),
            Some("oblique 10deg")
        );
        for bad in ["oblique 100deg", "bold"] {
            assert_eq!(read(style, bad), None, "{bad}");
        }
        assert_eq!(read("<percentage [0,\u{221e}]>", "-5%"), None);
        assert_eq!(
            read("<percentage [0,\u{221e}]>", "105%").as_deref(),
            Some("105%")
        );
        let width = "auto | <'font-width'>{1,2}";
        assert_eq!(read(width, "condensed").as_deref(), Some("condensed"));
        assert_eq!(read(width, "normal").as_deref(), Some("normal"));
        let features = "normal | <feature-tag-value>#";
        assert_eq!(read(features, "normal").as_deref(), Some("normal"));
        assert!(descriptor(features, "'liga' 0").is_err());
    }

    #[test]
    fn a_font_for_a_text_has_a_style_and_families() {
        // Chrome 159.
        let read = |text| wanted(text).expect("a known font");
        let own = |texts: &[&str]| Some(texts.iter().map(|text| (*text).to_owned()).collect());
        assert_eq!(
            read("Italic small-caps 700 condensed 16px/1.2 'My, Font', Segoe  UI Emoji"),
            own(&["italic", "700", "condensed", "My, Font", "Segoe UI Emoji"])
        );
        assert_eq!(
            read("20px Excalifont"),
            own(&["normal", "normal", "normal", "Excalifont"])
        );
        assert_eq!(read("caption"), own(&[]));
        for bad in [
            "invalid",
            "",
            "16px",
            "inherit",
            "16px a,,b",
            "bold serif",
            "16px a, inherit",
            "16px 1a",
            "16px var(--x)",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
        // The end of the text closes a string.
        for (text, family) in [
            ("16px '", ""),
            ("16px 'abc", "abc"),
            ("16px 'a\u{d55c}", "a\u{d55c}"),
            ("16px \"a, b", "a, b"),
        ] {
            assert_eq!(
                read(text),
                own(&["normal", "normal", "normal", family]),
                "{text}"
            );
        }
        assert!(wanted("16px \\41").is_err());
    }
}
