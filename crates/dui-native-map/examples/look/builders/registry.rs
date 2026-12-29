//! Keep the original registration order because builders share color and glyph tables.
//! An empty export name selects a Rust builder. Other entries reference live Node functions.
pub(in super::super) const CONTROLS: &[(&str, &str)] = &[
    ("back-button", "backButton"),
    ("button", "button"),
    ("button-group", "controlGroup"),
    ("calendar", ""),
    ("calendar-decoration", ""),
    ("chip", "token"),
    ("color-button", "colorButton"),
    ("date-picker", ""),
    ("divider", ""),
    ("drop-down-list", "menuPicker"),
    ("empty-state", ""),
    ("expander", "expander"),
    ("find-bar", "findBar"),
    ("gauge", "gauge"),
    ("group-box", ""),
    ("icon-label", "iconLabel"),
    ("labeled-value", "labeledValue"),
    ("link", ""),
    ("list", "list"),
    ("list-row", "listRow"),
    ("list-section", "listSection"),
    ("list-section-header", "sectionHeader"),
    ("navigation-bar", "navigationBar"),
    ("page", ""),
    ("page-dot", "pageDot"),
    ("page-indicator", "pageIndicator"),
    ("password-field", ""),
    ("picker-wheel", ""),
    ("plain-button", "plainButton"),
    ("progress-bar", "progress"),
    ("progress-ring", "progressRing"),
    ("refresh-indicator", "loadingRing"),
    ("row-check", "rowCheck"),
    ("row-handle", "rowHandle"),
    ("scrollbar", "scrollIndicator"),
    ("search-field", "search"),
    ("segment", "segment"),
    ("segmented-control", "segmentedControl"),
    ("slider", "slider"),
    ("split-view", "splitView"),
    ("stepper", "stepper"),
    ("switch", "toggle"),
    ("tab-bar", "tabBar"),
    ("tab-bar-item", "tabBarItem"),
    ("tab-sidebar", "tabSidebar"),
    ("tab-sidebar-item", "tabSidebarItem"),
    ("table", "table"),
    ("table-row", "tableRow"),
    ("text-area", ""),
    ("text-cursor", "textCursor"),
    ("text-field", ""),
    ("text-label", ""),
    ("toolbar", "toolbar"),
    ("toggle-button", "buttonToggle"),
    ("toolbar-button", "toolbarButton"),
];

#[test]
fn registry_has_unique_names() {
    let mut seen = std::collections::BTreeSet::new();
    for &(kind, _) in CONTROLS {
        assert!(seen.insert(kind));
    }
    assert_eq!(seen.len(), 55);
}
