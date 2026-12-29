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
    ("page-dot", ""),
    ("page-indicator", ""),
    ("password-field", ""),
    ("picker-wheel", ""),
    ("plain-button", "plainButton"),
    ("progress-bar", "progress"),
    ("progress-ring", "progressRing"),
    ("refresh-indicator", ""),
    ("row-check", "rowCheck"),
    ("row-handle", "rowHandle"),
    ("scrollbar", ""),
    ("search-field", "search"),
    ("segment", ""),
    ("segmented-control", ""),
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
    ("text-cursor", ""),
    ("text-field", ""),
    ("text-label", ""),
    ("toolbar", "toolbar"),
    ("toggle-button", "buttonToggle"),
    ("toolbar-button", "toolbarButton"),
];

#[test]
fn registry_has_unique_names() {
    let mut seen = std::collections::BTreeSet::new();
    for kind in CONTROLS
        .iter()
        .map(|row| row.0)
        .chain(PANELS.iter().copied())
    {
        assert!(seen.insert(kind));
    }
    assert_eq!(seen.len(), 78);
}

// Panels draw against the phone window and share one ordered table of tokens
// and glyphs. In particular menu items establish the inks used by swatches.
pub(in super::super) const PANELS: &[&str] = &[
    "action-sheet",
    "alert-dialog",
    "dialog-action",
    "sheet-action",
    "bottom-sheet",
    "color-picker",
    "font-picker",
    "dictionary-panel",
    "menu",
    "menu-item",
    "menu-palette",
    "menu-separator",
    "menu-swatch",
    "paste-button",
    "text-selection-toolbar",
    "popover",
    "share-sheet",
    "file-picker",
    "document-launch-screen",
    "text-format-panel",
    "text-format-row",
    "text-format-item",
    "text-format-style",
];
