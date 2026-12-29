//! Explicit receiver evidence for Gtk method inputs. Only documented
//! implementations of these interfaces and known subclasses are accepted.
//! https://docs.gtk.org/gtk4/iface.Orientable.html
//! https://docs.gtk.org/gtk4/iface.Editable.html
//! https://docs.gtk.org/gtk4/iface.FontChooser.html
//! https://docs.gtk.org/gtk4/class.CellRenderer.html
//! https://docs.gtk.org/gtk4/class.Widget.html
use super::F;

const ORIENTABLE: &[&str] = &[
    "Box",
    "BoxLayout",
    "CellAreaBox",
    "CellRendererProgress",
    "CellView",
    "CenterBox",
    "FlowBox",
    "Grid",
    "GridView",
    "LevelBar",
    "ListBase",
    "ListView",
    "Paned",
    "ProgressBar",
    "Range",
    "Scale",
    "ScaleButton",
    "Scrollbar",
    "Separator",
    "ShortcutsGroup",
    "ShortcutsSection",
    "SpinButton",
    "StackSwitcher",
    "VolumeButton",
];
const EDITABLE: &[&str] = &[
    "EditableLabel",
    "Entry",
    "PasswordEntry",
    "SearchEntry",
    "SpinButton",
    "Text",
];
const FONT_CHOOSER: &[&str] = &["FontButton", "FontChooserDialog", "FontChooserWidget"];
const CELL_RENDERERS: &[&str] = &[
    "CellRendererPixbuf",
    "CellRendererProgress",
    "CellRendererSpinner",
    "CellRendererText",
    "CellRendererToggle",
    "CellRendererAccel",
    "CellRendererCombo",
    "CellRendererSpin",
];
const WIDGETS: &[&str] = &[
    "AboutDialog",
    "ApplicationWindow",
    "AspectFrame",
    "Box",
    "Button",
    "Calendar",
    "CellView",
    "CenterBox",
    "CheckButton",
    "ColumnView",
    "Dialog",
    "DrawingArea",
    "DropDown",
    "Expander",
    "FlowBox",
    "FontDialogButton",
    "Frame",
    "GraphicsOffload",
    "Grid",
    "GridView",
    "HeaderBar",
    "IconView",
    "Image",
    "InfoBar",
    "Inscription",
    "Label",
    "LevelBar",
    "ListBox",
    "ListBoxRow",
    "ListView",
    "MenuButton",
    "Notebook",
    "Overlay",
    "Paned",
    "Picture",
    "Popover",
    "ProgressBar",
    "Range",
    "Scale",
    "ScaleButton",
    "SearchBar",
    "Separator",
    "Stack",
    "StackSwitcher",
    "Switch",
    "TextView",
    "ToggleButton",
    "TreeExpander",
    "TreeView",
    "Window",
];

pub(super) fn matches(class: &str, owner: Option<&F>) -> bool {
    // Without a separate element tag the qualified method itself supplies
    // the declaring type. Never substitute a receiver for an unqualified call.
    let Some(owner) = owner else { return true };
    let Some(name) = owner.text() else {
        return false;
    };
    let ty = name
        .strip_prefix("Gtk.")
        .or_else(|| name.strip_prefix("Gtk"))
        .unwrap_or(name);
    if ty == class {
        return true;
    }
    match class {
        "Orientable" => ORIENTABLE.contains(&ty),
        "Editable" => EDITABLE.contains(&ty),
        "FontChooser" => FONT_CHOOSER.contains(&ty),
        "CellRenderer" => CELL_RENDERERS.contains(&ty),
        "Widget" => WIDGETS.contains(&ty) || EDITABLE.contains(&ty) || FONT_CHOOSER.contains(&ty),
        "Window" => matches!(
            ty,
            "ApplicationWindow" | "Dialog" | "AboutDialog" | "FontChooserDialog"
        ),
        "Range" => ty == "Scale",
        _ => false,
    }
}
