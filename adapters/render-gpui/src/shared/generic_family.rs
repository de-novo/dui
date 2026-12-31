pub(super) fn chrome_family_stack(stack: &str) -> String {
    dui_layout::font_matching::installed::chrome_family_stack(
        stack,
        crate::installed_fonts::web_fonts(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_chrome_does_not_match_fall_through_to_the_next_family() {
        assert_eq!(
            chrome_family_stack("ui-monospace, \"SF Mono\", Menlo, monospace"),
            "Menlo, monospace"
        );
        assert_eq!(chrome_family_stack("-apple-system, system-ui"), "system-ui");
        #[cfg(not(target_family = "wasm"))]
        assert_eq!(chrome_family_stack("cursive"), "Apple Chancery");
    }
}
