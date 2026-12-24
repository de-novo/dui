//! The font file types a web page may bring and the bytes each one starts with. Browsers read
//! the bytes, not the file name, so an OpenType file named `.ttf` is still a font.

/// The file extensions an archived font asset may have.
pub const FONT_EXTENSIONS: [&str; 6] = ["woff2", "woff", "ttf", "otf", "ttc", "otc"];

/// The archive extension for a file name, when it names a font file type.
pub fn font_extension(path: &str) -> Option<&'static str> {
    let extension = path.rsplit_once('.')?.1.to_ascii_lowercase();
    FONT_EXTENSIONS
        .into_iter()
        .find(|known| *known == extension)
}

/// Whether a browser loads a `src` entry with this `format()` hint (CSS Fonts 4 §4.3.1). The
/// list is what Chrome 161 loads. The older `-variations` hints are strings only: Chrome skips
/// them written without quotes, which the model does not tell apart, and it skips
/// `collection-variations`, `ttf` and `otf`.
pub fn font_format_supported(format: &str) -> bool {
    matches!(
        format.trim().to_ascii_lowercase().as_str(),
        "woff2"
            | "woff"
            | "truetype"
            | "opentype"
            | "collection"
            | "woff2-variations"
            | "woff-variations"
            | "truetype-variations"
            | "opentype-variations"
    )
}

/// Whether a browser loads a `src` entry with this `tech()` keyword (CSS Fonts 4 §4.3.2). The
/// list is what Chrome 161 loads: it skips graphite, OpenType SVG and incremental fonts.
pub fn font_tech_supported(tech: &str) -> bool {
    matches!(
        tech.trim().to_ascii_lowercase().as_str(),
        "features-opentype"
            | "features-aat"
            | "color-colrv0"
            | "color-colrv1"
            | "color-sbix"
            | "color-cbdt"
            | "variations"
            | "palettes"
    )
}

/// The archive extension for font bytes, read from how they start.
pub fn font_type_of(bytes: &[u8]) -> Option<&'static str> {
    ["woff2", "woff", "otf", "ttf", "ttc"]
        .into_iter()
        .find(|extension| font_magic_matches(extension, bytes))
        .map(|extension| match (extension, bytes.starts_with(b"OTTO")) {
            ("otf", false) => "ttf",
            (extension, _) => extension,
        })
}

/// Whether `bytes` start as a font of the type `extension` names.
pub fn font_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    let single = bytes.starts_with(&[0, 1, 0, 0])
        || bytes.starts_with(b"true")
        || bytes.starts_with(b"OTTO");
    match extension {
        "woff2" => bytes.starts_with(b"wOF2"),
        "woff" => bytes.starts_with(b"wOFF"),
        "ttf" | "otf" => single,
        "ttc" | "otc" => bytes.starts_with(b"ttcf"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_type_from_the_bytes() {
        assert_eq!(font_extension("a/B.WOFF2"), Some("woff2"));
        assert_eq!(font_extension("a.eot"), None);
        assert!(font_magic_matches("ttf", b"OTTO...."));
        assert!(font_magic_matches("otc", b"ttcf...."));
        assert!(!font_magic_matches("woff", b"wOF2...."));
        assert_eq!(font_type_of(b"OTTO...."), Some("otf"));
        assert_eq!(font_type_of(b"true...."), Some("ttf"));
        assert_eq!(font_type_of(b"ttcf...."), Some("ttc"));
        assert_eq!(font_type_of(b"<html>.."), None);
        assert!(font_format_supported("Collection") && !font_format_supported("ttf"));
        assert!(font_format_supported("woff2-variations"));
        assert!(!font_format_supported("collection-variations"));
        assert!(font_tech_supported("color-COLRv1") && !font_tech_supported("color-svg"));
    }
}
