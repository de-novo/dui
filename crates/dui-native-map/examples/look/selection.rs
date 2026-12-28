//! Cases for which Catalyst still supplies the measurement. The picture comparison
//! and the table generator must make this decision for exactly the same reason.
pub(super) fn reason(kind: &str, variant: &str) -> Option<&'static str> {
    const GLASS: &str = "glass, which the bare runtime of an iPhone leaves out of its pictures";
    const LAYERS: &str = "layers that turn in space, which do not draw themselves";
    const WIDE: &str = "a control of a wide window, which an iPhone shows in another form";
    match kind {
        "button" if matches!(variant, "glass" | "prominent-glass" | "touch") => Some(GLASS),
        "page-indicator" if variant == "prominent" => Some(GLASS),
        "find-bar" | "navigation-bar" | "search-field" | "tab-bar" | "toolbar" => Some(GLASS),
        "date-picker" if variant == "wheels" => Some(LAYERS),
        "picker-wheel" => Some(LAYERS),
        "split-view" | "tab-sidebar" | "table" => Some(WIDE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variants_select_the_same_measurement_as_their_host() {
        for (kind, variant) in [
            ("button", "touch"),
            ("button", "glass"),
            ("button", "prominent-glass"),
            ("page-indicator", "prominent"),
        ] {
            assert_eq!(reason(kind, variant), reason("toolbar", ""));
            assert_eq!(reason(kind, ""), None);
        }
        assert_eq!(reason("date-picker", "wheels"), reason("picker-wheel", ""));
        assert_eq!(reason("date-picker", "inline"), None);
        assert_ne!(reason("table", ""), reason("toolbar", ""));
    }
}
