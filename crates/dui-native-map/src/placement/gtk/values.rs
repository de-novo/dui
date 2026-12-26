//! GObject enum values arrive as integers, C constants, qualified SDK
//! names or nicks. The property determines the type, including for aliases
//! in the registry that share a destination but use different enums.
//! Public API: https://docs.gtk.org/gtk4/ and https://docs.gtk.org/Pango/
//! (enum.Type, flags.ShowFlags and flags.FontChooserLevel).
use super::*;

struct Enum {
    paths: &'static [&'static str],
    name: &'static str,
    prefix: &'static str,
    members: &'static [&'static str],
}

const fn enumeration(
    paths: &'static [&'static str],
    name: &'static str,
    prefix: &'static str,
    members: &'static [&'static str],
) -> Enum {
    Enum {
        paths,
        name,
        prefix,
        members,
    }
}

// Members in numeric SDK order. GTK and Pango wrap modes in particular
// disagree about the meanings of 0, 2 and 3.
const ENUMS: &[Enum] = &[
    enumeration(
        &[
            "Box.baseline-position",
            "BoxLayout.baseline-position",
            "CenterBox.baseline-position",
        ],
        "Gtk.BaselinePosition",
        "GTK_BASELINE_POSITION_",
        &["top", "center", "bottom"],
    ),
    enumeration(
        &[
            "Orientable.orientation",
            "ListBase.orientation",
            "IconView.item-orientation",
        ],
        "Gtk.Orientation",
        "GTK_ORIENTATION_",
        &["horizontal", "vertical"],
    ),
    enumeration(
        &["Widget.halign", "Widget.valign"],
        "Gtk.Align",
        "GTK_ALIGN_",
        &[
            "fill",
            "start",
            "end",
            "center",
            "baseline-fill",
            "baseline-center",
        ],
    ),
    enumeration(
        &["Widget.overflow", "Svg.overflow"],
        "Gtk.Overflow",
        "GTK_OVERFLOW_",
        &["visible", "hidden"],
    ),
    enumeration(
        &["SizeGroup.mode"],
        "Gtk.SizeGroupMode",
        "GTK_SIZE_GROUP_",
        &["none", "horizontal", "vertical", "both"],
    ),
    enumeration(
        &["TreeViewColumn.sizing"],
        "Gtk.TreeViewColumnSizing",
        "GTK_TREE_VIEW_COLUMN_",
        &["grow-only", "autosize", "fixed"],
    ),
    enumeration(
        &["Picture.content-fit"],
        "Gtk.ContentFit",
        "GTK_CONTENT_FIT_",
        &["fill", "contain", "cover", "scale-down"],
    ),
    enumeration(
        &["MenuButton.direction"],
        "Gtk.ArrowType",
        "GTK_ARROW_",
        &["up", "down", "left", "right", "none"],
    ),
    enumeration(
        &["Notebook.tab-pos", "Popover.position"],
        "Gtk.PositionType",
        "GTK_POS_",
        &["left", "right", "top", "bottom"],
    ),
    enumeration(
        &[
            "ScrolledWindow.hscrollbar-policy",
            "ScrolledWindow.vscrollbar-policy",
        ],
        "Gtk.PolicyType",
        "GTK_POLICY_",
        &["always", "automatic", "never", "external"],
    ),
    enumeration(
        &["ScrolledWindow.window-placement"],
        "Gtk.CornerType",
        "GTK_CORNER_",
        &["top-left", "bottom-left", "top-right", "bottom-right"],
    ),
    enumeration(
        &[
            "Image.icon-size",
            "CellRendererPixbuf.icon-size",
            "CellRendererSpinner.size",
        ],
        "Gtk.IconSize",
        "GTK_ICON_SIZE_",
        &["inherit", "normal", "large"],
    ),
    enumeration(
        &["Settings.gtk-font-rendering"],
        "Gtk.FontRendering",
        "GTK_FONT_RENDERING_",
        &["automatic", "manual"],
    ),
    enumeration(
        &[
            "Settings.gtk-interface-color-scheme",
            "CssProvider.prefers-color-scheme",
        ],
        "Gtk.InterfaceColorScheme",
        "GTK_INTERFACE_COLOR_SCHEME_",
        &["unsupported", "default", "dark", "light"],
    ),
    enumeration(
        &[
            "Settings.gtk-interface-contrast",
            "CssProvider.prefers-contrast",
        ],
        "Gtk.InterfaceContrast",
        "GTK_INTERFACE_CONTRAST_",
        &["unsupported", "no-preference", "more", "less"],
    ),
    enumeration(
        &["Label.natural-wrap-mode"],
        "Gtk.NaturalWrapMode",
        "GTK_NATURAL_WRAP_",
        &["inherit", "none", "word"],
    ),
    enumeration(
        &["TextView.wrap-mode", "TextTag.wrap-mode"],
        "Gtk.WrapMode",
        "GTK_WRAP_",
        &["none", "char", "word", "word-char"],
    ),
    enumeration(
        &[
            "Label.wrap-mode",
            "Inscription.wrap-mode",
            "CellRendererText.wrap-mode",
        ],
        "Pango.WrapMode",
        "PANGO_WRAP_",
        &["word", "char", "word-char", "none"],
    ),
    enumeration(
        &[
            "Label.justify",
            "TextView.justification",
            "TextTag.justification",
        ],
        "Gtk.Justification",
        "GTK_JUSTIFY_",
        &["left", "right", "center", "fill"],
    ),
    enumeration(
        &["CellRendererText.alignment"],
        "Pango.Alignment",
        "PANGO_ALIGN_",
        &["left", "center", "right"],
    ),
    enumeration(
        &[
            "Label.ellipsize",
            "CellRendererText.ellipsize",
            "ProgressBar.ellipsize",
        ],
        "Pango.EllipsizeMode",
        "PANGO_ELLIPSIZE_",
        &["none", "start", "middle", "end"],
    ),
    enumeration(
        &["TextTag.direction"],
        "Gtk.TextDirection",
        "GTK_TEXT_DIR_",
        &["none", "ltr", "rtl"],
    ),
    enumeration(
        &["TextTag.overline"],
        "Pango.Overline",
        "PANGO_OVERLINE_",
        &["none", "single"],
    ),
    enumeration(
        &["TextTag.underline", "CellRendererText.underline"],
        "Pango.Underline",
        "PANGO_UNDERLINE_",
        &[
            "none",
            "single",
            "double",
            "low",
            "error",
            "single-line",
            "double-line",
            "error-line",
        ],
    ),
    enumeration(
        &["TextTag.style", "CellRendererText.style"],
        "Pango.Style",
        "PANGO_STYLE_",
        &["normal", "oblique", "italic"],
    ),
    enumeration(
        &["TextTag.variant", "CellRendererText.variant"],
        "Pango.Variant",
        "PANGO_VARIANT_",
        &[
            "normal",
            "small-caps",
            "all-small-caps",
            "petite-caps",
            "all-petite-caps",
            "unicase",
            "title-caps",
        ],
    ),
    enumeration(
        &["TextTag.stretch", "CellRendererText.stretch"],
        "Pango.Stretch",
        "PANGO_STRETCH_",
        &[
            "ultra-condensed",
            "extra-condensed",
            "condensed",
            "semi-condensed",
            "normal",
            "semi-expanded",
            "expanded",
            "extra-expanded",
            "ultra-expanded",
        ],
    ),
];

const TABS: Enum = enumeration(
    &[
        "Entry.tabs",
        "Label.tabs",
        "Text.tabs",
        "TextTag.tabs",
        "TextView.tabs",
    ],
    "Pango.TabAlign",
    "PANGO_TAB_",
    &["left", "right", "center", "decimal"],
);
const MARKS: Enum = enumeration(
    &["TextTag.show-spaces"],
    "Pango.ShowFlags",
    "PANGO_SHOW_",
    &["none", "spaces", "line-breaks", "ignorables"],
);
const CHOOSER: Enum = enumeration(
    &["FontChooser.level"],
    "Gtk.FontChooserLevel",
    "GTK_FONT_CHOOSER_LEVEL_",
    &["family", "style", "size", "variations", "features"],
);
const DIALOG: Enum = enumeration(
    &["FontDialogButton.level"],
    "Gtk.FontLevel",
    "GTK_FONT_LEVEL_",
    &["family", "face", "font", "features"],
);

fn index(value: &F) -> Option<usize> {
    let raw = value.number()?;
    (raw >= 0. && raw.fract() == 0.).then_some(raw as usize)
}

fn scalar(value: &F) -> &F {
    if value.pairs().len() == 1 {
        value
            .field("value")
            .or_else(|| value.field("api"))
            .unwrap_or(value)
    } else {
        value
    }
}

impl Enum {
    fn named(&self, name: &str) -> Option<usize> {
        let suffix = name
            .strip_prefix(self.prefix)
            .or_else(|| name.strip_prefix(self.name)?.strip_prefix('.'))
            .unwrap_or(name);
        let nick = suffix.to_ascii_lowercase().replace('_', "-");
        // GTK_ALIGN_BASELINE is the old name of GTK_ALIGN_BASELINE_FILL.
        let nick = if self.name == "Gtk.Align" && nick == "baseline" {
            "baseline-fill"
        } else {
            &nick
        };
        self.members.iter().position(|&member| member == nick)
    }

    fn member(&self, value: &F) -> Option<F> {
        let raw = scalar(value);
        let at = index(raw).or_else(|| self.named(raw.text()?))?;
        Some(text(*self.members.get(at)?))
    }

    // The first member names zero. Each subsequent member is one bit.
    // Keep unknown bits, duplicates and contradictory zero flags unresolved.
    fn flags(&self, value: &F) -> Option<usize> {
        let raw = scalar(value);
        let limit = 1 << (self.members.len() - 1);
        if let Some(mask) = index(raw) {
            return (mask < limit).then_some(mask);
        }
        let names = if let F::List(items) = raw {
            items
                .iter()
                .map(|item| scalar(item).text())
                .collect::<Option<Vec<_>>>()?
        } else {
            raw.text()?.split('|').map(str::trim).collect()
        };
        if names.is_empty() {
            return None;
        }
        let mut mask = 0;
        for name in &names {
            let at = self.named(name)?;
            if at == 0 {
                return (names.len() == 1).then_some(0);
            }
            let bit = 1 << (at - 1);
            if mask & bit != 0 {
                return None;
            }
            mask |= bit;
        }
        Some(mask)
    }
}

fn tabs(value: &F) -> Option<F> {
    let F::List(items) = value.at("tabs") else {
        return None;
    };
    let mut result = value.clone();
    let mut stops = Vec::with_capacity(items.len());
    for stop in items {
        let mut entry = stop.clone();
        entry.put("alignment", TABS.member(stop.at("alignment"))?);
        stops.push(entry);
    }
    result.put("tabs", F::List(stops));
    Some(result)
}

pub(super) fn normalized(path: &str, value: &F) -> Option<F> {
    if TABS.paths.contains(&path) {
        return tabs(value);
    }
    if MARKS.paths.contains(&path) {
        let bits = MARKS.flags(value)?;
        if bits == 0 {
            return Some(text("none"));
        }
        return Some(F::List(
            MARKS.members[1..]
                .iter()
                .enumerate()
                .filter(|(i, _)| bits & (1 << i) != 0)
                .map(|(_, &name)| text(name))
                .collect(),
        ));
    }
    ENUMS
        .iter()
        .find(|kind| kind.paths.contains(&path))?
        .member(value)
}

pub(super) fn paths() -> F {
    F::List(
        ENUMS
            .iter()
            .chain([&TABS, &MARKS])
            .flat_map(|kind| kind.paths.iter().copied().map(text))
            .collect(),
    )
}

pub(super) fn values(v: &F) -> F {
    F::List(
        v.items()
            .iter()
            .map(|entry| {
                let input = entry.at("value");
                normalized(entry.string("path").unwrap_or_default(), input)
                    .filter(|output| output != input)
                    .unwrap_or(F::Null)
            })
            .collect(),
    )
}

// A dialog level is an enum, not the bitmask used by GtkFontChooser.
// Compare the selected level with the registered parts of that control.
pub(super) fn hidden(v: &F) -> Result<F> {
    let rule = v.at("rule");
    let value = v.at("value");
    let mask = if rule.has("names") {
        DIALOG
            .member(value)
            .and_then(|name| index(rule.at("levels").at(name.text()?)))
    } else {
        CHOOSER.flags(value)
    }
    .ok_or_else(|| format!("{} is no level of detail", value.to_json()))?;
    Ok(F::List(
        rule.at("parts")
            .pairs()
            .iter()
            .filter(|(_, bit)| index(bit).is_some_and(|b| mask & b == 0))
            .map(|(name, _)| text(name))
            .collect(),
    ))
}
