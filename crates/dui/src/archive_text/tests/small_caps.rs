//! Small capitals in a page's own face: the archive tells a feature by its other glyph, as the
//! viewer's text system does, and measures made-up capitals at their smaller size.

use crate::archive_text::{ArchiveText, session::FontSession, test_support::fixture_with_data};
use dui_core::source_model as sm;
use dui_layout::{GlyphShape, TextMeasurer};

fn cell_font(file: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../adapters/render-web/fixtures/cell-fonts/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).expect("cell font")
}

#[test]
fn a_small_capital_as_wide_as_its_letter_is_the_fonts_own() {
    for (file, own) in [("cell-caps.ttf", true), ("cell-boxes.ttf", false)] {
        let dir = tempfile::tempdir().expect("dir");
        let (model, style) = fixture_with_data(dir.path(), cell_font(file));
        let model: sm::SourceModel = serde_json::from_value(model).expect("model");
        let path = dir.path().join("model.json");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        // cell-caps.ttf: `smcp` puts a box of the same advance in place of `a`.
        assert_eq!(m.has_glyph_for("smcp", 'a', &style), own, "{file}");
        assert_eq!(m.has_glyph_for("c2sc", 'A', &style), own, "{file}");
        assert!(!m.has_glyph_for("pcap", 'a', &style), "{file}");
    }
}

#[test]
fn made_up_small_capitals_are_measured_in_the_face_at_their_size() {
    let dir = tempfile::tempdir().expect("dir");
    let (model, mut style) = fixture_with_data(dir.path(), cell_font("cell-boxes.ttf"));
    let model: sm::SourceModel = serde_json::from_value(model).expect("model");
    let path = dir.path().join("model.json");
    let mut session = FontSession::new(&path);
    let mut m = ArchiveText::new(&model, &mut session);
    let whole = m.measure("AB", &style, None).width;
    style.font.glyphs = Some(GlyphShape {
        size: 0.7,
        ..GlyphShape::default()
    });
    let small = m.local("AB", &style, None).expect("measured in the face");
    assert!(
        (small.width - whole * 0.7).abs() < 1e-9,
        "{} {whole}",
        small.width
    );
    // The line keeps the metrics of the font size.
    assert_eq!(small.height, 12.);
    assert_eq!(m.found.estimated, 0);
    // Any other change of the glyphs is still not shaped by the archive.
    style.font.glyphs = Some(GlyphShape {
        size: 0.7,
        scale_x: 2.0,
        ..GlyphShape::default()
    });
    assert!(m.local("AB", &style, None).is_err());
}

#[test]
fn mixed_text_with_made_up_capitals_is_measured_as_one_run() {
    let dir = tempfile::tempdir().expect("dir");
    let (model, mut style) = fixture_with_data(dir.path(), cell_font("cell-boxes.ttf"));
    let model: sm::SourceModel = serde_json::from_value(model).expect("model");
    let path = dir.path().join("model.json");
    let mut session = FontSession::new(&path);
    let mut m = ArchiveText::new(&model, &mut session);
    style.font.glyphs = Some(GlyphShape {
        size: 0.7,
        ..GlyphShape::default()
    });
    // The face has neither the emoji nor ß: the whole run goes to the fallback, never half
    // to the face and half to an estimate.
    let text = "a\u{1f44b}\u{1f3fc}\u{df}";
    assert_eq!(
        m.measure(text, &style, None),
        m.fallback.measure(text, &style, None)
    );
}
