//! The colors that a look offers for a kind of control.
use super::*;
#[test]
fn omitted_variant_includes_all_chip_colors_but_null_is_a_filter() {
    let rows = run(vec![
        json!(["paletteItems", ["android-material", "chip"]]),
        json!(["paletteItems", ["android-material", "chip", null]]),
        json!(["paletteItems", ["android-material", "chip"]]),
    ]);
    assert_eq!(
        rows[0],
        json!([
            "outline",
            "onSurfaceVariant",
            "secondaryContainer",
            "onSecondaryContainer",
            "onSurface",
            "primary"
        ])
    );
    assert_eq!(
        rows[1],
        json!([
            "outline",
            "onSurfaceVariant",
            "onSurface",
            "primary",
            "onSecondaryContainer"
        ])
    );
    assert_eq!(rows[2], rows[0]);
}
