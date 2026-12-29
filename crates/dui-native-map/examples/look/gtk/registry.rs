//! Builder order determines the first missing observation reported by
//! Adwaita. GTK's own theme sorts this same set in its table host.
use super::*;
use parts::*;
type Builder = fn(Js, bool) -> Reply;
const CONTROLS: &[(&str, Builder)] = &[
    ("tooltip", window_host::build_tooltip),
    ("window", window_host::build_window),
    ("about-credit", about::build_about_credit),
    ("about-dialog", about::build_about_dialog),
    ("app-picker", picker::build_app_picker),
    ("app-row", picker::build_app_row),
    ("alert-dialog", overlays::build_alert_dialog),
    ("button", locked),
    ("calendar", calendar::build_calendar),
    ("checkbox", choices::build_checkbox),
    ("color-button", buttons::build_color_button),
    ("color-picker", chooser::build_chooser),
    ("dialog-action", buttons::build_dialog_action),
    ("divider", |f, gtk| panes::build_pane(f, gtk, "divider")),
    ("drop-down-list", buttons::combo::build_drop_down_list),
    ("expander", |f, gtk| panes::build_pane(f, gtk, "expander")),
    ("font-picker", font::build_font_picker),
    ("gauge", |f, gtk| ranges::build_range(f, gtk, "gauge")),
    ("grid-cell", model_lists::build_grid_cell),
    ("grid-list", model_lists::build_grid),
    ("group-box", |f, gtk| panes::build_pane(f, gtk, "group-box")),
    ("icon", |f, gtk| panes::build_pane(f, gtk, "icon")),
    ("icon-button", buttons::build_button),
    ("keyboard-shortcut-label", shortcuts::build_shortcut_label),
    (
        "keyboard-shortcuts-column",
        shortcuts::build_shortcuts_column,
    ),
    ("keyboard-shortcuts-group", shortcuts::build_shortcuts_group),
    ("keyboard-shortcuts-row", shortcuts::build_shortcuts_row),
    (
        "keyboard-shortcuts-section",
        shortcuts::build_shortcuts_section,
    ),
    (
        "keyboard-shortcuts-window",
        shortcuts::build_shortcuts_window,
    ),
    ("link", buttons::build_link),
    ("list", rows::build_list),
    ("list-row", rows::build_list_row),
    ("list-section-header", model_lists::build_section_title),
    ("menu", overlays::build_menu),
    ("menu-bar", overlays::build_menu_bar),
    ("menu-bar-item", overlays::build_menu_bar_item),
    ("menu-button", buttons::build_menu_button),
    ("menu-item", overlays::build_menu_item),
    ("menu-separator", overlays::build_menu_separator),
    ("message-bar", |f, gtk| {
        panes::build_pane(f, gtk, "message-bar")
    }),
    ("navigation-sidebar", |f, gtk| {
        panes::build_pane(f, gtk, "navigation-sidebar")
    }),
    ("navigation-sidebar-item", |f, gtk| {
        panes::build_pane(f, gtk, "navigation-sidebar-item")
    }),
    ("number-field", fields::build_number_field),
    ("page", |f, gtk| panes::build_pane(f, gtk, "page")),
    ("pane-divider", |f, gtk| {
        panes::build_pane(f, gtk, "pane-divider")
    }),
    ("password-field", fields::build_password_field),
    ("popover", overlays::build_popover),
    ("progress-bar", |f, gtk| {
        ranges::build_range(f, gtk, "progress-bar")
    }),
    ("progress-ring", |f, gtk| {
        ranges::build_range(f, gtk, "progress-ring")
    }),
    ("radio-button", choices::build_radio),
    ("scrollbar", |f, gtk| {
        ranges::build_range(f, gtk, "scrollbar")
    }),
    ("search-field", fields::build_search_field),
    ("segment", choices::build_segment),
    ("segmented-control", choices::build_segments),
    ("slider", |f, gtk| ranges::build_range(f, gtk, "slider")),
    ("status-bar", |f, gtk| {
        panes::build_pane(f, gtk, "status-bar")
    }),
    ("switch", choices::build_toggle),
    ("tab", |f, gtk| panes::build_pane(f, gtk, "tab")),
    ("tab-strip", |f, gtk| panes::build_pane(f, gtk, "tab-strip")),
    ("table", rows::build_table),
    ("table-row", rows::build_table_row),
    ("text-area", fields::build_text_area),
    ("text-field", fields::build_text_field),
    ("text-label", |f, gtk| {
        panes::build_pane(f, gtk, "text-label")
    }),
    ("title-bar", bars::build_title_bar),
    ("toggle-button", buttons::build_button),
    ("toolbar", bars::build_toolbar),
    ("tree", rows::build_tree),
    ("tree-expander", model_lists::build_tree_expander),
    ("tree-item", rows::build_tree_item),
    ("volume-button", buttons::build_volume_button),
    ("window-controls", bars::build_window_controls),
];
fn locked(f: Js, gtk: bool) -> Reply {
    boxes::with_lock(f, buttons::build_button(f, gtk)?, t("button-lock-held"))
}
fn control(f: Js, gtk: bool, kind: &str) -> Reply {
    let (_, builder) = CONTROLS
        .iter()
        .find(|(name, _)| *name == kind)
        .ok_or_else(|| format!("unknown GTK control {kind}"))?;
    builder(f, gtk)
}
operation!(gtk_kinds, |_receiver| {
    let keys = Js::array();
    for &(kind, _) in CONTROLS {
        push(keys, t(kind))
    }
    Ok(keys)
});
operation!(gtk_control, |f, gtk, kind| control(
    f,
    gtk.yes(),
    &kind.text()
));
fn alias(entry: Js, kind: &str) -> Reply {
    let out = entry.copy();
    let root = entry.field("root").copy();
    match kind {
        "dialog" => return Ok(entry),
        "wide-button" => {
            let style = root.field("style").copy();
            style.write("width", t("fill"));
            root.write("style", style)
        }
        "font-button" => {
            let label = part("label", object([("whiteSpace", t("nowrap"))]));
            label.write("slot", t("label"));
            label.write("text", t("None"));
            let size = object([("name", t("size")), ("slot", t("size")), ("text", t("10"))]);
            root.write("parts", list([label, size]))
        }
        _ => return Err(format!("unknown GTK alias {kind}")),
    }
    out.write("root", root);
    Ok(out)
}
operation!(gtk_alias, |entry, kind| alias(entry, &kind.text()));
