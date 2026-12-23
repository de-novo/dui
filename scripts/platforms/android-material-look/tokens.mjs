// The colors and the text styles of the `android-material` look that differ from `material3`.

const SCHEMES = ["light", "dark"];
const round = (value) => Math.round(value * 100) / 100;

/// Token to the text that is drawn in it. The library has the later colors of Material for
/// what stands on a container.
const TEXTS = {
  onPrimaryContainer: "floating-action-button.extended",
  onSecondaryContainer: "button.tonal",
  onTertiaryContainer: "floating-action-button.extended-tertiary",
  onTooltip: "tooltip",
};

/// A row of a menu has the highlight of the framework's lists, not the one of Material. Under a
/// finger it is measured in the middle of the ripple, which is fainter at the ends.
export const rowHighlights = (cases) =>
  Object.fromEntries(
    ["hovered", "pressed", "focused"].map((state) => [
      `row${state[0].toUpperCase()}${state.slice(1)}`,
      {
        ...Object.fromEntries(
          SCHEMES.map((scheme) => [
            scheme,
            cases[`menu-item-${state}`].scenes[scheme].measured.fill,
          ]),
        ),
        source: "measured",
      },
    ]),
  );

export function colorsOf({ cases }) {
  const both = (read) => ({
    ...Object.fromEntries(SCHEMES.map((scheme) => [scheme, read(scheme)])),
    source: "measured",
  });
  const texts = Object.entries(TEXTS).map(([token, id]) => [
    token,
    both((scheme) => cases[id].scenes[scheme].colors[0]),
  ]);
  // The switch is the one view with the highlight of appcompat, not that of Material.
  const highlight = (states) =>
    both((scheme) => cases[`switch-${states}`].scenes[scheme].measured.halo);
  return {
    ...Object.fromEntries(texts),
    switchPressed: highlight("pressed"),
    switchFocused: highlight("focused"),
    switchCheckedPressed: highlight("checked-pressed"),
    switchCheckedFocused: highlight("checked-focused"),
    tooltip: both((scheme) => cases.tooltip.scenes[scheme].measured.fill),
    ...rowHighlights(cases),
    // The handle of a slider that is disabled covers its track, so it lets nothing through.
    sliderDisabledHandle: both(
      (scheme) =>
        cases["slider-disabled"].scenes[scheme].measured.row.find(
          ([start, length]) => start >= 97 && length === 4,
        )[2],
    ),
  };
}

/// Text style to a text that is drawn in it, by its case and its place there.
const STYLES = {
  headlineSmall: ["alert-dialog", 0],
  titleLarge: ["navigation-bar", 0],
  titleMedium: ["navigation-bar-subtitle", 1],
  titleSmall: ["tab-strip", 1],
  bodyLarge: ["menu-item", 0],
  bodyMedium: ["alert-dialog", 1],
  bodySmall: ["text-field-label-error", 1],
  labelLarge: ["button", 0],
  labelMedium: ["tab-bar", 1],
  labelSmall: ["list-row-full", 0],
};

/// A text view is as high as its font asks for, with the room the font wants around it; the
/// line heights of Material are for other toolkits. The letter spacing is a share of the size.
export function textsOf({ cases }, base) {
  const own = Object.entries(STYLES).map(([name, [id, at]]) => {
    const { size, weight, letterSpacing = 0 } = cases[id].parts.labels[at].font;
    const spacing = round(size * letterSpacing);
    const { style } = base.text[name];
    if (style.fontSize !== size) throw new Error(`${name} is ${size}sp in ${id}`);
    return [
      name,
      {
        style: {
          fontSize: size,
          fontWeight: weight,
          letterSpacing:
            Math.abs(spacing - style.letterSpacing) < 0.01 ? style.letterSpacing : spacing,
          fontExtentPadding: "font-extents",
        },
        source: "measured",
      },
    ];
  });
  return Object.fromEntries(own);
}
