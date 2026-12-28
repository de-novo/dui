//! JavaScript MIME types shared by classic scripts, module responses and
//! dedicated workers. DOM values can be longer than the CSS token buffer.
use super::utf16;
pub const MODULES: [&str; 4] = ["", "javascript", "json", "css"];

// https://mimesniff.spec.whatwg.org/#javascript-mime-type
pub fn javascript(input: &[u8]) -> bool {
    const TYPES: &[&[u8]] = &[
        b"application/ecmascript",
        b"application/javascript",
        b"application/x-ecmascript",
        b"application/x-javascript",
        b"text/ecmascript",
        b"text/javascript",
        b"text/javascript1.0",
        b"text/javascript1.1",
        b"text/javascript1.2",
        b"text/javascript1.3",
        b"text/javascript1.4",
        b"text/javascript1.5",
        b"text/jscript",
        b"text/livescript",
        b"text/x-ecmascript",
        b"text/x-javascript",
    ];
    let Some(essence) = input.split(|&b| b == b';').next() else {
        return false;
    };
    TYPES
        .iter()
        .any(|expected| expected.eq_ignore_ascii_case(essence.trim_ascii()))
}

// DOM script type attributes historically use ECMAScript String.trim.
// Preserve that whitespace set, including BOM and excluding NEXT LINE.
fn media_type(input: &str, classic: bool, no_module: bool) -> usize {
    let mime = input
        .split(';')
        .next()
        .unwrap_or_default()
        .trim_matches(|ch: char| (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}');
    if classic {
        return usize::from(!no_module && (mime.is_empty() || javascript(mime.as_bytes())));
    }
    if javascript(mime.as_bytes()) {
        return 1;
    }
    if mime.eq_ignore_ascii_case("text/css") {
        return 3;
    }
    let Some((major, minor)) = mime.split_once('/') else {
        return 0;
    };
    let standard = (major.eq_ignore_ascii_case("application")
        || major.eq_ignore_ascii_case("text"))
        && minor.eq_ignore_ascii_case("json");
    let suffix = !major.is_empty()
        && !minor.contains('/')
        && minor.len() > 5
        && minor.as_bytes()[minor.len() - 5..].eq_ignore_ascii_case(b"+json");
    if standard || suffix { 2 } else { 0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_script_mime(classic: bool, no_module: bool) -> usize {
    utf16::read(|units| {
        let end = units
            .iter()
            .position(|unit| *unit == u16::from(b';'))
            .unwrap_or(units.len());
        media_type(&String::from_utf16_lossy(&units[..end]), classic, no_module)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_defaults_do_not_relax_the_module_type_check() {
        for value in ["", "\u{feff}\t", "; charset=utf-8"] {
            assert_eq!(media_type(value, true, false), 1);
            assert_eq!(media_type(value, true, true), 0);
            assert_eq!(media_type(value, false, false), 0);
        }
        for value in [
            "TEXT/JAVASCRIPT",
            "application/x-ecmascript; charset=utf-8",
            "text/javascript1.5",
        ] {
            assert!(javascript(value.as_bytes()));
            assert_eq!(MODULES[media_type(value, false, false)], "javascript");
            assert_eq!(media_type(value, true, true), 0);
        }
        for value in [
            "module",
            "text/javascript1.6",
            "text/jscriptx",
            "\u{85}text/javascript",
        ] {
            assert_eq!(media_type(value, true, false), 0);
        }
    }

    #[test]
    fn response_types_keep_their_mime_essence_after_long_parameters() {
        for (value, expected) in [
            ("text/css; charset=utf-8", "css"),
            ("text/json", "json"),
            ("application/problem+JSON", "json"),
            ("example/document+json", "json"),
            ("text/+json", ""),
            ("a/b/c+json", ""),
            ("image/json", ""),
            ("application/jsonp", ""),
            ("text/css-extra", ""),
        ] {
            utf16::write(value);
            assert_eq!(MODULES[dui_script_mime(false, false)], expected);
            assert_eq!(dui_script_mime(true, false), 0);
        }
        utf16::write(&format!(
            "{}text/javascript;{}",
            " ".repeat(5000),
            "x".repeat(8000)
        ));
        assert_eq!(MODULES[dui_script_mime(false, false)], "javascript");
    }
}
