// The colors and the text styles of the `android-material2` look.
import { rowHighlights } from "../android-material-look/tokens.mjs";

const SCHEMES = ["light", "dark"];
const round = (value) => Math.round(value * 100) / 100;

/// A color to the case and the place in its pictures that shows it.
const PAINTS = {
  primary: ["button", "fill"],
  secondary: ["floating-action-button", "fill"],
  error: ["badge", "fill"],
  // In the dark a surface is lighter the higher it stands.
  card: ["card", "fill"],
  menu: ["menu", "fill"],
  bar: ["tab-bar", "fill"],
  sheet: ["bottom-sheet.plain", "fill"],
  dialog: ["alert-dialog", "fill"],
  picker: ["date-picker", "fill"],
  pickerMode: ["time-picker", "mode"],
  snackBar: ["snack-bar", "fill"],
  tooltip: ["tooltip", "fill"],
  // A chip paints its color over that of the page and lets nothing through.
  chip: ["chip.assist", "fill"],
  chipSelected: ["chip.filter-selected", "fill"],
  chipChosen: ["chip.choice-selected", "fill"],
  chipDisabled: ["chip.assist-disabled", "fill"],
  switchThumb: ["switch", "thumb"],
  switchThumbChecked: ["switch-checked", "thumb"],
  switchThumbCheckedDisabled: ["switch-checked-disabled", "thumb"],
  switchTrack: ["switch", "track"],
  switchTrackChecked: ["switch-checked", "track"],
  switchTrackDisabled: ["switch-disabled", "track"],
  switchTrackCheckedDisabled: ["switch-checked-disabled", "track"],
  focused: ["checkbox-focused", "halo"],
};

/// A color to the case and the text that is drawn in it.
const TEXTS = {
  onPrimary: ["button", 0],
  // The host draws the digits of a badge in the color that stands on the accent color too.
  onError: ["button", 0],
  onSecondary: ["floating-action-button.extended", 0],
  onSurface: ["checkbox-label", 0],
  textPrimary: ["menu-item", 0],
  textDisabled: ["menu-item-disabled", 0],
  textSecondary: ["navigation-bar-subtitle", 1],
  dialogTitle: ["alert-dialog", 0],
  onChip: ["chip.assist", 0],
  onChipDisabled: ["chip.assist-disabled", 0],
  onSnackBar: ["snack-bar", 0],
  snackBarAction: ["snack-bar-action", 1],
  onTooltip: ["tooltip", 0],
};

/// The color of the run of `row` that covers `x`.
const seenAt = (row, x) => row.find(([start, length]) => start <= x && x < start + length)[2];

export function colorsOf({ cases, colors: { window } }) {
  const both = (read) => ({
    ...Object.fromEntries(SCHEMES.map((scheme) => [scheme, read(scheme)])),
    source: "measured",
  });
  const table = (places, read) =>
    Object.fromEntries(
      Object.entries(places).map(([token, [id, name]]) => [
        token,
        both((scheme) => read(cases[id].scenes[scheme], name)),
      ]),
    );
  const row = (id, x) => both((scheme) => seenAt(cases[id].scenes[scheme].measured.row, x));
  // A field paints its color over that of the page, so it is the same on a raised surface.
  const field = (id) => both((scheme) => cases[id].scenes[scheme].measured.column[0][2]);
  return {
    background: { ...window, source: "measured" },
    surface: { ...window, source: "measured" },
    ...table(PAINTS, ({ measured }, name) => measured[name]),
    ...table(TEXTS, ({ colors }, at) => colors[at]),
    ...rowHighlights(cases),
    onSurfaceVariant: both((scheme) => cases["tab-bar"].scenes[scheme].colors[1]),
    field: field("text-field-label"),
    fieldDisabled: field("text-field-label-disabled"),
    // The line of a mark, and the ripple below it, where no other part covers them.
    mark: row("checkbox", 15.5),
    markDisabled: row("checkbox-disabled", 15.5),
    pressed: row("checkbox-pressed", 24),
    checkedPressed: row("radio-button-checked-pressed", 9.5),
    // As faint as the theme makes what is disabled, which is less so in the dark.
    progressTrack: row("progress-bar", 100),
  };
}

/// Text style to a text that is drawn in it, by its case and its place there.
const STYLES = {
  titleLarge: ["navigation-bar", 0],
  titleMedium: ["navigation-bar-subtitle", 1],
  titleSmall: ["navigation-drawer.permanent", 1],
  bodyLarge: ["menu-item", 0],
  bodyMedium: ["alert-dialog", 1],
  bodySmall: ["text-field-label-error", 1],
  labelLarge: ["button", 0],
};

/// The digits of a badge, from the library's own style: the badge answers no text.
const BADGE = {
  style: { fontSize: 10, fontWeight: 500, letterSpacing: 0.89 },
  source: "resources",
};

/// A text view is as high as its font asks for. The host tells the letter spacing as a share of
/// the size with three decimals; the library has it in steps of 0.05sp.
export function textsOf({ cases }) {
  const read = Object.fromEntries(
    Object.entries(STYLES).map(([name, [id, at]]) => {
      const { size, weight, letterSpacing = 0 } = cases[id].parts.labels[at].font;
      const style = {
        fontSize: size,
        fontWeight: weight,
        letterSpacing: round(Math.round(size * letterSpacing * 20) / 20),
        fontExtentPadding: "font-extents",
      };
      if (name === "labelLarge") style.textTransform = "uppercase";
      return [name, { style, source: "measured" }];
    }),
  );
  return { ...read, badge: BADGE };
}
