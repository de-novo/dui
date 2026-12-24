// Font values of Apple's platforms: text styles, system fonts, fonts by name, what a descriptor's
// attributes and traits make of a font, and sizes that follow the reader's text size. What UIKit
// resolves is measured (`scripts/platforms/apple-values.mjs`, `scripts/platforms/apple-fonts.mjs`).
import measured from "../../rules/input/native-values/apple-measured.v1.json" with { type: "json" };
import resolved from "../../rules/input/native-values/apple-font-traits.v1.json" with { type: "json" };
import { gapAt, gapWith, styleGap } from "./text-style-gaps.mjs";
import { problem, typed, typeOf } from "./value-types.mjs";

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const own = (record, name) => (Object.hasOwn(record ?? {}, name) ? record[name] : undefined);
const finite = (arg) => (arg && arg.unit === undefined && Number.isFinite(arg.value) ? arg.value : undefined);
const lengthOf = (arg) => (arg?.unit === "dp" && Number.isFinite(arg.value) ? arg.value : finite(arg));
const dp = (value) => ({ value, unit: "dp" });
const optional = (arg) => (arg === undefined || arg.value === null ? undefined : arg);
const fontOf = (arg) => (typeOf(arg?.value) === "font" ? arg.value : undefined);

// CSS weights of the SDK's weight names, measured with the system's own HTML reader.
export const WEIGHTS = {
  ultraLight: 100,
  thin: 200,
  light: 300,
  regular: 400,
  medium: 500,
  semibold: 600,
  bold: 700,
  heavy: 800,
  black: 900,
};
const weightName = (platform, trait) => {
  const weights = measured.platforms[platform].fontWeights;
  return Object.keys(weights).find((name) => Math.abs(weights[name].value - trait) < 0.005);
};
// A font record. `boldWeight` is what `bold()` turns the weight into, which Apple defines
// per text style ("emphasized weight") and is not always bold. `textStyle` names the style.
function font(fields) {
  const record = {};
  for (const [name, arg] of Object.entries(fields)) if (arg !== undefined) record[name] = arg;
  return typed("font", record);
}
/** The font at another size: the gap between the lines of a text style grows with it. */
const sized = (base, size) => font({ ...base, size: dp(size), leading: gapAt(base.leading, size / base.size?.value) });

function textStyle(platform, style, environment, fields = {}) {
  const table = measured.platforms[platform].textStyles;
  const alias = { title: "title1", caption: "caption1" }[style] ?? style;
  if (!Object.hasOwn(table, alias)) return;
  const sizes = table[alias];
  // Text styles follow the reader's text size on iOS. macOS has one fixed set.
  const category = platform === "macOS" ? "large" : environment.contentSize;
  if (!Object.hasOwn(sizes, category ?? ""))
    return problem("The text style depends on the environment: contentSize");
  const { size, weight } = sizes[category];
  const swift = { title1: "title", caption1: "caption" }[alias] ?? alias;
  const bold = measured.platforms[platform].swiftWeights[swift]?.[1];
  return font({
    size: dp(size),
    design: { value: "default" },
    weight: { value: weightName(platform, weight) },
    boldWeight: bold === undefined ? undefined : { value: weightName(platform, bold) },
    textStyle: { value: alias },
    leading: styleGap(sizes[category], fields.design?.value),
    ...fields,
  });
}
function systemFont(platform, { size, weight, width, design, italic, features }) {
  if (!size || size.unit !== "dp" || !(size.value > 0)) return;
  const named = optional(weight);
  if (named && !Object.hasOwn(WEIGHTS, named.value)) return;
  const table = measured.platforms[platform].swiftWeights;
  const plain = !named || named.value === "regular";
  const [, bold] = optional(design) ? table.systemDesign : table.system;
  return font({
    size,
    design: optional(design) ?? { value: "default" },
    weight: named ?? { value: "regular" },
    boldWeight: plain ? { value: weightName(platform, bold) } : undefined,
    width: optional(width),
    italic: optional(italic),
    features: optional(features),
  });
}
const FEATURES = {
  monospacedDigit: { tnum: 1 },
  smallCaps: { smcp: 1, c2sc: 1 },
  lowercaseSmallCaps: { smcp: 1 },
  uppercaseSmallCaps: { c2sc: 1 },
};

// --- Fonts by name ---

/**
 * The font of a name, which only the font files know: `environment.fonts` has, by PostScript
 * name, full name, or family and face, `{ family, weight, italic }`, the weight as the SDK names it.
 */
function namedFont(name, size, { fonts } = {}) {
  if (typeof name !== "string" || !(size > 0)) return;
  const found = own(fonts, name);
  if (!found) return problem(`The font depends on the environment: fonts, which does not name ${name}`);
  const { family, weight = "regular", italic = false } = found;
  if (typeof family !== "string" || !Object.hasOwn(WEIGHTS, weight)) return;
  return familyFont(family, size, { weight, italic });
}
const familyFont = (family, size, { weight = "regular", italic = false, ...more } = {}) =>
  font({ size: dp(size), familyName: { value: family }, weight: { value: weight }, italic: italic ? { value: true } : undefined, ...more });

// --- Traits ---

const CHANGING = { traitBold: "bold", traitCondensed: "condensed", traitItalic: "italic", traitMonoSpace: "mono" };
const SILENT = new Set(resolved.silent);

/**
 * The font that a set of symbolic traits makes. The set replaces the traits that the font had. A
 * font of a family gets the face of that weight and slant; what a system font becomes depends on
 * its weight or text style in ways that follow no rule, so the measured result is read.
 */
function withTraits(platform, base, names) {
  if (!Array.isArray(names) || platform !== "iOS") return;
  if (base.families) return problem("The traits of a font with a list of fallbacks are not modeled");
  const strange = names.find((name) => !Object.hasOwn(CHANGING, name) && !SILENT.has(name));
  if (strange) return problem(`What ${strange} makes of a font is not modeled`);
  const set = names.map((name) => CHANGING[name]).filter(Boolean).sort();
  if (base.familyName) {
    if (names.some((name) => name === "traitCondensed" || name === "traitExpanded")) return problem("The widths of a font family are not known");
    const { weight: _, boldWeight: __, italic: ___, familyName, size, ...rest } = base;
    return familyFont(familyName.value, size.value, { weight: set.includes("bold") ? "bold" : "regular", italic: set.includes("italic"), ...rest });
  }
  if ((base.design?.value ?? "default") !== "default") return problem("What traits make of a system font with a design is not measured");
  const [weight, ...more] = own(own(resolved.traits, base.textStyle?.value ?? base.weight?.value), set.join(" ") || "none")?.split(" ") ?? [];
  if (!weight) return;
  const { boldWeight: _, width: __, italic: ___, ...rest } = base;
  return font({
    ...rest,
    design: { value: more.includes("mono") ? "monospaced" : "default" },
    weight: { value: weight },
    italic: more.includes("italic") ? { value: true } : undefined,
    width: more.includes("semiCondensed") ? { value: "semiCondensed" } : undefined,
  });
}

/** One entry of a dictionary of traits: a number for the weight, the slant and the width. */
function withTrait(platform, base, name, arg) {
  if (name === "symbolic") return withTraits(platform, base, [arg.value].flat());
  const value = arg.value;
  const isSystem = !base.familyName;
  if (name === "weight") {
    const weight = typeof value === "string" ? value : weightName(platform, value);
    return Object.hasOwn(WEIGHTS, weight ?? "") ? font({ ...base, weight: { value: weight }, boldWeight: undefined }) : problem("The weight of the font has no name");
  }
  // The system font has no face for a slant alone, and stays upright.
  if (name === "slant") return isSystem || value === 0 ? { value: base } : font({ ...base, italic: { value: true } });
  if (name !== "width") return;
  if (!isSystem) return problem("The widths of a font family are not known");
  const widths = measured.platforms[platform].fontWidths;
  const width = typeof value === "string" ? value : Object.keys(widths).find((one) => Math.abs(widths[one].value - value) < 0.005);
  return width ? font({ ...base, width: { value: width } }) : problem("The width of the font has no name");
}

// --- Features ---

// A feature setting is a type and a selector of the SFNT registry (SFNTLayoutTypes.h). Each of
// these sets the same glyphs as the OpenType feature beside it, in every font of iOS 26.5 tried.
const FEATURE_SETTINGS = {
  "1.3": { liga: 0 },
  "1.4": { dlig: 1 },
  "6.0": { tnum: 1 },
  "6.1": { pnum: 1 },
  "10.1": { sups: 1 },
  "10.2": { subs: 1 },
  "10.3": { ordn: 1 },
  "11.2": { frac: 1 },
  "21.0": { onum: 1 },
  "21.1": { lnum: 1 },
  "33.0": { case: 1 },
  "36.1": { calt: 0 },
  "37.1": { smcp: 1 },
  "38.1": { c2sc: 1 },
};
const STYLISTIC_SETS = 35;

function featureOf({ type, selector }) {
  const [kind, choice] = [type, selector].map(finite);
  // The selectors of the stylistic sets are in pairs: on for set n is 2n.
  if (kind === STYLISTIC_SETS && choice >= 2 && choice <= 40) return { [`ss${String(Math.floor(choice / 2)).padStart(2, "0")}`]: choice % 2 === 0 ? 1 : 0 };
  return own(FEATURE_SETTINGS, `${kind}.${choice}`);
}

// --- Attributes ---

/** A matrix that only makes the glyphs larger, as a factor of the size. */
function growth(matrix) {
  if (typeOf(matrix) !== "matrix") return;
  const [a, b, c, d, tx, ty] = matrix.length === 16 ? [0, 1, 4, 5, 12, 13].map((at) => matrix[at]) : matrix;
  return a > 0 && a === d && [b, c, tx, ty].every((part) => part === 0) ? a : undefined;
}
function withMatrix(base, matrix) {
  const factor = growth(matrix);
  return factor === undefined ? problem("The model has no matrix for the glyphs of a font") : sized(base, base.size.value * factor);
}

// UIKit sizes a font without a size like this, and gives a descriptor without a family this one.
const [DEFAULT_SIZE, DEFAULT_FAMILY] = [12, "Helvetica"];

const ATTRIBUTES = {
  // The system font keeps its family, whatever a descriptor asks for.
  family: (base, { value }) => (base.familyName && typeof value === "string" ? familyFont(value, base.size.value) : { value: base }),
  name: (base, { value }, { environment }) => namedFont(value, base.size.value, environment),
  face: (base, { value }, { environment }) => (base.familyName ? namedFont(`${base.familyName.value} ${value}`, base.size.value, environment) : { value: base }),
  textStyle: (base, { value }, { platform, environment }) => {
    const made = textStyle(platform, value, environment);
    return fontOf(made) ? sized(made.value, base.size.value) : made;
  },
  size: (base, arg) => (lengthOf(arg) > 0 ? sized(base, lengthOf(arg)) : { value: base }),
  traits: (base, { value }, { platform }) =>
    isRecord(value) ? Object.entries(value).reduce((made, [name, arg]) => (fontOf(made) ? withTrait(platform, made.value, name, arg) : made), { value: base }) : undefined,
  featureSettings: (base, { value }) => {
    const settings = Array.isArray(value) ? value.map((one) => featureOf(one ?? {})) : [undefined];
    if (settings.includes(undefined)) return problem("A feature setting of the font has no OpenType feature");
    return font({ ...base, features: { value: Object.assign({}, base.features?.value, ...settings) } });
  },
  matrix: (base, { value }) => withMatrix(base, value),
  fixedAdvance: () => problem("One advance for all glyphs needs the width of each glyph"),
  // A name for lists of fonts, which matches none.
  visibleName: (base) => ({ value: base }),
  cascadeList: (base, { value }) => {
    const fonts = Array.isArray(value) ? value.map((one) => (typeOf(one) === "font" ? one.familyName?.value : undefined)) : [undefined];
    if (!base.familyName || fonts.includes(undefined)) return problem("The fonts after the first are not known by their families");
    const { familyName, ...rest } = base;
    return font({ ...rest, families: { value: [familyName.value, ...fonts] } });
  },
};
const ORDER = Object.keys(ATTRIBUTES);

/** A font with the attributes of a descriptor, the family first and what changes it after. */
function withAttributes(base, attributes, around) {
  if (!isRecord(attributes)) return;
  const names = Object.keys(attributes);
  const strange = names.find((name) => !Object.hasOwn(ATTRIBUTES, name));
  if (strange) return problem(`The font attribute ${strange} is not modeled`);
  return names
    .sort((one, other) => ORDER.indexOf(one) - ORDER.indexOf(other))
    .reduce((made, name) => (fontOf(made) ? ATTRIBUTES[name](made.value, attributes[name], around) : made), { value: base });
}

// --- Sizes that follow the text size setting ---

const lineOf = ({ lineHeight, leading }) => lineHeight + leading;

/**
 * How much larger the reader's text size makes the lines of a text style. The usual distance of
 * two lines is in whole points; `toPoints` says whether the grown one is too. UIFontMetrics
 * rounds it for a length and not for a font, as each of the measured values has it.
 */
function growthOf(style, platform, { contentSize }, toPoints = (line) => line) {
  const sizes = own(measured.platforms[platform].textStyles, { title: "title1", caption: "caption1" }[style] ?? style);
  if (!sizes) return;
  if (platform === "macOS") return 1;
  const size = own(sizes, contentSize ?? "");
  return size ? toPoints(lineOf(size)) / Math.round(lineOf(sizes.large)) : problem("The size depends on the environment: contentSize");
}
/** A length grown with a text style, on whole pixels of the screen. */
function scaledLength(value, style, { platform, environment }) {
  const factor = growthOf(style, platform, environment, Math.round);
  if (typeof factor !== "number") return factor;
  if (value === undefined) return undefined;
  const grown = value * factor;
  if (platform === "macOS" || Number.isInteger(grown)) return dp(grown);
  const { displayScale } = environment;
  if (!(displayScale > 0)) return problem("The length depends on the environment: displayScale");
  return dp(Math.round(grown * displayScale) / displayScale);
}
const styleOf = (metrics) => (typeOf(metrics?.value) === "fontMetrics" ? metrics.value.style?.value : undefined);

// --- Recipes ---

export const FONT_RECIPES = {
  textStyle: ({ style, design, weight }, { platform, environment }) =>
    textStyle(platform, style?.value, environment, {
      ...(optional(design) ? { design } : {}),
      ...(optional(weight) ? { weight, boldWeight: undefined } : {}),
    }),
  systemFont: (args, { platform }) => systemFont(platform, args),
  // A font with one trait changed.
  fontWith: (args, { set }) => {
    const base = args.self?.value;
    if (typeOf(base) !== "font") return;
    if (args.isActive?.value === false) return { value: base };
    // Only text styles come in several leadings; a font of a given size stays as it is.
    if (set.leading)
      return base.textStyle ? font({ ...base, leading: gapWith(base.leading, base.textStyle.value, args.leading?.value) }) : { value: base };
    const next = { ...base };
    for (const [field, from] of Object.entries(set)) {
      if (field === "features") {
        next.features = { value: { ...base.features?.value, ...FEATURES[from] } };
        continue;
      }
      const given = typeof from === "string" ? args[from] : { value: from.is };
      if (!given || given.value === null) return;
      next[field] = given;
    }
    if (set.weight) delete next.boldWeight;
    return font(next);
  },
  boldFont: (args) => {
    const base = args.self?.value;
    if (typeOf(base) !== "font") return;
    if (args.isActive?.value === false) return { value: base };
    if (!base.boldWeight) return problem("The bold weight of this font is not known");
    const { boldWeight, ...rest } = base;
    return font({ ...rest, weight: boldWeight });
  },
  scaleFont: (args) => {
    const base = args.self?.value;
    const factor = finite(args.factor);
    if (typeOf(base) !== "font" || !(factor > 0) || base.size?.unit !== "dp") return;
    return sized(base, base.size.value * factor);
  },
  // A font for a descriptor. A size of 0 keeps the descriptor's own size (UIFont.h).
  descriptorFont: (args) => {
    const base = args.descriptor?.value;
    if (typeOf(base) !== "font" || args.size?.unit !== "dp" || !(args.size.value >= 0)) return;
    return args.size.value === 0 ? font(base) : sized(base, args.size.value);
  },
  namedFont: ({ name, size, matrix }, { environment }) => {
    const made = namedFont(name?.value, lengthOf(size) ?? DEFAULT_SIZE, environment);
    return fontOf(made) && matrix ? withMatrix(made.value, matrix.value) : made;
  },
  fontTraits: (args, { platform }) => fontOf(args.self) && withTraits(platform, args.self.value, [args.symbolicTraits?.value ?? []].flat()),
  fontAttributes: ({ self, attributes }, around) =>
    withAttributes(self ? fontOf(self) : fontOf(familyFont(DEFAULT_FAMILY, DEFAULT_SIZE)), attributes?.value ?? {}, around),
  // One attribute that has a method of its own.
  fontAttribute: ({ self, value }, { attribute, ...around }) => fontOf(self) && value && withAttributes(self.value, { [attribute]: value }, around),
  scaledFont: ({ self, font: given, maximumPointSize: most }, { platform, environment }) => {
    const base = fontOf(given);
    const factor = growthOf(styleOf(self), platform, environment);
    if (!base || typeof factor !== "number") return factor && typeof factor !== "number" ? factor : undefined;
    // A font ends at whole points, at the usual text size too.
    return sized(base, Math.min(Math.round(base.size.value * factor), lengthOf(most) || Infinity));
  },
  scaledValue: ({ self, value }, around) => scaledLength(lengthOf(value), styleOf(self), around),
  scaledMetric: ({ value, style }, around) => scaledLength(lengthOf(value), style?.value ?? "body", around),
};
