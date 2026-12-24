// The colors of the `android-views` look: what the theme answers for its attributes, and the
// shares of them that the pictures show.
const SCHEMES = ["light", "dark"];

/// Token to the attribute of the theme.
const ATTRIBUTES = {
  textPrimary: "textColorPrimary",
  textSecondary: "textColorSecondary",
  textTertiary: "textColorTertiary",
  hint: "textColorHint",
  label: "textColorPrimaryDisableOnly",
  disabled: "textColorPrimaryDisableOnlyDisabled",
  accent: "colorAccent",
  control: "colorControlNormal",
  button: "colorButtonNormal",
  buttonDisabled: "colorButtonNormalDisabled",
  inverse: "textColorPrimaryInverse",
  background: "colorBackground",
  floating: "colorBackgroundFloating",
  primary: "colorPrimary",
  thumb: "colorSwitchThumbNormal",
  thumbDisabled: "colorSwitchThumbNormalDisabled",
  error: "colorError",
  foreground: "colorForeground",
  progressBase: "colorProgressBackgroundNormal",
};

const both = (read) => Object.fromEntries(SCHEMES.map((scheme) => [scheme, read(scheme)]));
const share = (color, opacity) => `${color.slice(0, 7)}${Math.round(opacity * 255).toString(16).padStart(2, "0")}`;

/// The paint that shows as one color where it lies over a gray ground, from its opacity and its light.
const above = (seen, ground) => {
  const read = (paint) => [Number.parseInt(paint.slice(1, 3), 16), Number.parseInt(paint.slice(7) || "ff", 16) / 255];
  const [[light, alpha], [below, under]] = [read(seen), read(ground)];
  const opacity = (alpha - under) / (1 - under);
  const gray = Math.round((light * alpha - below * under * (1 - opacity)) / opacity).toString(16).padStart(2, "0");
  return share(`#${gray.repeat(3)}`, opacity);
};

/// A color at the opacity the theme gives what is disabled, or what has yet to be filled.
const faint = (theme, attribute, times = 1) => both((scheme) => share(theme[scheme][attribute], theme[scheme].disabledAlpha ** times));

export function colorsOf({ theme, cases }) {
  const seen = (id, name) => both((scheme) => cases[id].scenes[scheme].measured[name]);
  const tokens = Object.fromEntries(Object.entries(ATTRIBUTES).map(([token, attribute]) => [token, both((scheme) => theme[scheme][attribute])]));
  Object.assign(tokens, {
    controlDisabled: faint(theme, "colorControlNormal"),
    /// What has yet to be filled in a view that is disabled as well.
    controlFaintest: faint(theme, "colorControlNormal", 2),
    accentFaint: faint(theme, "colorAccent"),
    inverseFaint: faint(theme, "textColorPrimary"),
    controlTrack: faint(theme, "colorProgressBackgroundNormal"),
    switchTrack: both((scheme) => cases["switch-bare"].scenes[scheme].measured.track),
    divider: seen("divider", "fill"),
    highlight: seen("button.borderless-focused", "fill"),
    hovered: seen("button.borderless-hovered", "fill"),
    pressed: seen("button.borderless-pressed", "fill"),
    header: seen("date-picker", "header"),
    dial: seen("time-picker", "dial"),
    tooltip: seen("tooltip", "fill"),
    scrollThumb: seen("scrollbar", "thumb"),
    badgeEdge: seen("avatar-empty", "edge"),
    badgeCorner: seen("avatar-empty", "inner"),
    mediaPanel: seen("media-controls", "panel"),
    mediaEdge: both((scheme) => above(cases["media-controls"].scenes[scheme].measured.edge, cases["media-controls"].scenes[scheme].measured.panel)),
    mediaText: both((scheme) => cases["media-controls"].scenes[scheme].colors[0]),
    onHeader: both((scheme) => cases["date-picker"].scenes[scheme].colors[1]),
    onHeaderFaint: both((scheme) => cases["date-picker"].scenes[scheme].colors[0]),
    choice: both((scheme) => cases["list-row.choice"].scenes[scheme].colors[0]),
    onTooltip: both((scheme) => cases.tooltip.scenes[scheme].colors[0]),
  });
  return Object.fromEntries(Object.entries(tokens).map(([token, color]) => [token, { ...color, source: "measured", ...(token === "accent" ? { author: "accentColor" } : {}) }]));
}
