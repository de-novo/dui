// What a UISearchBar draws around its field: the lines at its edges, the fill of a dark or a tinted
// bar, and the pictures that the application puts behind the bar, its field and its scope bar. Glass
// that lies over one of them takes its colors from there.
import { FULL } from "../appkit-look/colors.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { label, seen } from "./shared.mjs";

const at = (name) => `search-field.bar.${name}`;
const BAR = "variant:bar";
/// A dark bar has a fill of its own, unless it is minimal; a picture takes its place.
const BLACK = [BAR, "has:dark", "!has:minimal", "!slot:bar-background|bar-tint"];
const HAS_LINES = [BAR, "!has:minimal", "!slot:bar-background"];
/// The two ways in which the field stands over more than the window: what the application put there,
/// and the fill of a dark bar.
const GROUNDS = [[BAR, "slot:bar-background|bar-tint"], BLACK];

const SCHEMES = ["light", "dark"];
const channels = (hex) => [1, 3, 5].map((from) => Number.parseInt(hex.slice(from, from + 2), 16));
const luminance = ([red, green, blue]) => 0.2126 * red + 0.7152 * green + 0.0722 * blue;
const byte = (value) => Math.round(value).toString(16).padStart(2, "0");

/// The glass as it changes the colors behind it: each channel becomes `own + channel × keep +
/// luminance × gray`. What it shows of the window and of two strong colors gives the three numbers:
/// gray stays gray, and the red of red and orange tell the color from its luminance.
function glassOf(facts, scheme) {
  const over = (name) => ({ behind: channels(seen(facts, at(name), "bar", scheme)), shown: channels(seen(facts, at(name), "fill", scheme)) });
  const [dark, plain, tinted, orange] = ["dark", "minimal", "tinted-opaque", "background"].map(over);
  // Over gray the channel is the luminance.
  const window = scheme === "light" ? channels(facts.system.window.light) : plain.behind;
  const both = (plain.shown[0] - dark.shown[0]) / (window[0] - dark.behind[0]);
  const own = dark.shown[0] - both * dark.behind[0];
  // Red loses its green and blue to its luminance, which orange gives the green that light glass
  // still shows; dark glass shows the red of both.
  const channel = scheme === "light" ? 1 : 0;
  const gray = [tinted, orange].map(({ behind, shown }) => {
    const [level, color] = [luminance(behind), behind[channel]];
    return (shown[channel] - own - both * color) / (level - color);
  });
  const mean = (gray[0] + gray[1]) / 2;
  return { own: own / 255, keep: both - mean, gray: mean };
}

/// The same as a matrix over the colors behind the glass.
function material(facts, scheme) {
  const { own, keep, gray } = glassOf(facts, scheme);
  const digits = (value) => Math.round(value * 10_000) / 10_000;
  const weights = [0.2126, 0.7152, 0.0722].map((share) => share * gray);
  const row = (channel) => [...weights.map((weight, one) => digits(weight + (one === channel ? keep : 0))), 0, digits(own)];
  return { kind: "filters", operations: [{ kind: "blur", radius: { value: 4, unit: "dp" } }, { kind: "colorMatrix", values: [...row(0), ...row(1), ...row(2), 0, 0, 0, 1, 0] }] };
}
/// Glass over what the application put behind it, in place of its fill over the window.
export const overGround = (facts) => ({
  style: { background: "#00000000", backdropBlur: material(facts, "light") },
  dark: { backdropBlur: material(facts, "dark") },
});

/// The black or the white that turns the color beside a line into that of the line.
function lineColor(facts, name) {
  const [light, dark] = SCHEMES.map((scheme) => {
    const [bar, line] = ["bar", "top"].map((probe) => channels(seen(facts, at(name), probe, scheme)));
    const from = Math.max(...bar);
    const to = line[bar.indexOf(from)];
    return to < from ? `#000000${byte(255 * (1 - to / from))}` : `#ffffff${byte((255 * (to - from)) / (255 - from))}`;
  });
  return { light, dark, source: "measured" };
}

/// How much of its tint a bar shows that lets the window through, from the white that red has there.
function thin(facts) {
  const [through, opaque] = ["tinted", "tinted-opaque"].map((name) => channels(seen(facts, at(name), "bar"))[1]);
  return round(1 - (through - opaque) / channels(facts.system.window.light)[1]);
}

/// The bar behind the field: what fills it, and a line at its top and at its bottom.
export function barGround(facts, field) {
  const { height } = facts.frame(at("default"));
  facts.add("searchBarLine", lineColor(facts, "default"));
  facts.add("searchBarLineBlack", lineColor(facts, "dark"));
  facts.add("searchBarLineTint", lineColor(facts, "tinted-opaque"));
  const box = { position: "absolute", left: -field.x, right: -field.x, top: round(0 - field.y), height };
  const line = (name, side, ...only) => ({
    name,
    only: [...HAS_LINES, ...only],
    style: { position: "absolute", left: 0, right: 0, [side]: 0, height: 0.5, background: "$searchBarLine" },
    when: [{ if: BLACK, style: { background: "$searchBarLineBlack" } }, { if: ["slot:bar-tint"], style: { background: "$searchBarLineTint" } }],
  });
  return {
    name: "bar",
    only: [BAR],
    source: "measured",
    style: box,
    when: [{ if: BLACK, style: { background: facts.color("searchBarBlack", at("dark"), "bar") } }],
    parts: [
      { name: "bar-tint", only: ["slot:bar-tint", "!slot:bar-background"], slot: "bar-tint", style: { ...FULL, opacity: thin(facts) }, when: [{ if: ["has:opaque"], style: { opacity: 1 } }] },
      { name: "bar-background", only: ["slot:bar-background"], slot: "bar-background", style: { ...FULL, alignItems: "stretch" } },
      line("bar-top", "top"),
      line("bar-bottom", "bottom", "!slot:scopes"),
    ],
  };
}

/// The field over such a bar: its glass is a part of its own, over the bar.
export function groundedField(facts, field, edge) {
  const { style, dark } = overGround(facts);
  const picture = "slot:field-background";
  const bare = { background: "#00000000", surfaceLighting: "none", surfaceRelief: "none", surfaceReflection: "none", boxShadow: "none" };
  const glass = (name, conditions) => ({
    name,
    only: [...conditions, `!${picture}`],
    source: "measured",
    style: { ...FULL, borderRadius: field.height / 2, ...edge, ...style },
    when: [{ if: ["scheme:dark"], style: dark }],
  });
  return {
    when: [...GROUNDS, [BAR, picture]].map((conditions) => ({ if: conditions, style: bare })),
    parts: [
      ...GROUNDS.map((conditions, one) => glass(`glass-${one + 1}`, conditions)),
      // The picture is as wide as the field, at its own height.
      { name: "field-background", only: [picture], slot: "field-background", source: "measured", style: { ...FULL, alignItems: "center" } },
    ],
  };
}

/// The picture behind the scope bar, from the end of the bar down.
export function scopeGround(facts, field) {
  const top = facts.frame(at("default")).height;
  const height = round(facts.frame(at("scopes-background")).height - top);
  return { name: "scopes-background", only: ["slot:scopes", "slot:scopes-background"], slot: "scopes-background", source: "measured", style: { position: "absolute", left: -field.x, right: -field.x, top: round(top - field.y), height, alignItems: "stretch" } };
}

/// The color of the placeholder in a dark bar.
export function darkPlaceholder(facts) {
  facts.add("searchPlaceholderBlack", { ...label(facts, at("dark"), "Search").color, source: "search" });
  return { if: [BAR, "has:dark"], style: { color: "$searchPlaceholderBlack" } };
}

export const SEARCH_BARS_OPEN = [
  { if: [BAR, "has:dark", "slot:text"], what: "The color of the words in a dark search bar, which the UIKit host has not measured" },
  { if: ["slot:scopes-background"], what: "The chosen scope over a picture: UIKit's capsule makes the strong colors behind it stronger; one see-through color is drawn" },
  { if: [BAR], what: "An iPhone gives the bar 64 points and the field 44; the sizes of Mac Catalyst are drawn, whose pictures show the glass" },
];
