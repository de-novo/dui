use super::*;

#[test]
fn css_text_transform_matches_layout_mapping() {
    assert_eq!(apply_css_text_transform("aa bb", "uppercase"), "AA BB");
    assert_eq!(apply_css_text_transform("AA Bb", "lowercase"), "aa bb");
    assert_eq!(apply_css_text_transform("aa bb", "capitalize"), "Aa Bb");
    assert_eq!(apply_css_text_transform("aa bb", "none"), "aa bb");
    assert_eq!(apply_css_text_transform("ß", "uppercase"), "SS");
    assert_eq!(apply_css_text_transform("aa bb", "full-width"), "aa bb");
}
