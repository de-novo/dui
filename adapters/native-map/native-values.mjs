// Named values of an SDK: constants, enum cases and the functions that build a value.
//
// A resolved fact may name such a value instead of spelling it out:
//
//   { api: "UIKit.UIColor.systemBlue" }
//   { api: "UIKit.UIColor.init(white:alpha:)", args: { white: { value: 0.5 }, alpha: { value: 1 } } }
//
// Argument names are the parameter names of the declaration; `self` is the receiver of a
// method. `rules/input/native-values/*.v1.json` states what each name means. A value that
// depends on the appearance, text size or accent color needs the fact's `environment`:
// `{colorScheme, contrast, level, contentSize, accentColor}`. Without it the value stays
// unresolved and names what is missing.
import apple from "../../rules/input/native-values/apple.v1.json" with { type: "json" };
import measured from "../../rules/input/native-values/apple-measured.v1.json" with { type: "json" };
import { throughFamilies } from "./native-inputs.mjs";
import { hasOnly, isColor } from "./native-shapes.mjs";
import { problem, problemOf, typed, typeOf } from "./value-types.mjs";
import { textTab } from "./tab-stops.mjs";
import { gapAt, gapWith, styleGap } from "./text-style-gaps.mjs";
import { concat, identity, invert, rotation, scaling, translation } from "./native-matrix.mjs";
import { meshLayers, meshPoints } from "./mesh-gradient.mjs";

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const finite = (arg) => (arg && arg.unit === undefined && Number.isFinite(arg.value) ? arg.value : undefined);
const dp = (value) => ({ value, unit: "dp" });
const optional = (arg) => (arg === undefined || arg.value === null ? undefined : arg);

// --- Colors ---

const byte = (n) => Math.round(n * 255);
const inUnit = (n) => n !== undefined && n >= 0 && n <= 1;
function color(parts) {
  // A tiny excess is rounding in a color space conversion, not a wide color.
  const near = parts.map((n) => (n < 0 && n > -1e-3 ? 0 : n > 1 && n < 1.001 ? 1 : n));
  if (near.some((n) => n === undefined || !Number.isFinite(n))) return;
  if (!near.every(inUnit)) return problem("The color lies outside sRGB, which the model's color cannot hold");
  return typed("color", near.map(byte));
}
const encode = (n) => {
  const m = Math.abs(n);
  return Math.sign(n) * (m <= 0.0031308 ? 12.92 * m : 1.055 * m ** (1 / 2.4) - 0.055);
};
const decode = (n) => {
  const m = Math.abs(n);
  return Math.sign(n) * (m <= 0.04045 ? m / 12.92 : ((m + 0.055) / 1.055) ** 2.4);
};
// CSS Color 4 §17: linear Display P3 to linear sRGB, both with the D65 white.
const P3_TO_SRGB = [
  [1.2249401763, -0.2249401763, 0],
  [-0.0420569547, 1.0420569547, 0],
  [-0.0196375546, -0.0786360456, 1.0982736001],
];
const times = (matrix, v) => matrix.map((row) => row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
// CSS Color 4 §9.2: Oklab, which SwiftUI calls the perceptual gradient space.
const TO_LMS = [
  [0.4122214708, 0.5363325363, 0.0514459929],
  [0.2119034982, 0.6806995451, 0.1073969566],
  [0.0883024619, 0.2817188376, 0.6299787005],
];
const TO_LAB = [
  [0.2104542553, 0.793617785, -0.0040720468],
  [1.9779984951, -2.428592205, 0.4505937099],
  [0.0259040371, 0.7827717662, -0.808675766],
];
const FROM_LAB = [
  [1, 0.3963377774, 0.2158037573],
  [1, -0.1055613458, -0.0638541728],
  [1, -0.0894841775, -1.291485548],
];
const FROM_LMS = [
  [4.0767416621, -3.3077115913, 0.2309699292],
  [-1.2684380046, 2.6097574011, -0.3413193965],
  [-0.0041960863, -0.7034186147, 1.707614701],
];
const SPACES = {
  sRGB: (rgb) => rgb,
  sRGBLinear: (rgb) => rgb.map(encode),
  displayP3: (rgb) => times(P3_TO_SRGB, rgb.map(decode)).map(encode),
};
function inSpace(space, rgb, alpha) {
  if (!Object.hasOwn(SPACES, space) || rgb.includes(undefined)) return;
  return color([...SPACES[space](rgb), alpha]);
}
function hsb(h, s, v) {
  if (![h, s, v].every(inUnit)) return [undefined];
  const channel = (n) => {
    const k = (n + h * 6) % 6;
    return v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return [channel(5), channel(3), channel(1)];
}
const alphaOf = (arg) => (arg === undefined ? 1 : finite(arg));

// The variant of a named color for an appearance, most specific first.
const LEVELS = { base: undefined, elevated: "elevated" };
const CONTRASTS = { normal: undefined, high: "high" };
function variantOf(variants, environment, follows) {
  const keys = Object.keys(variants);
  const needs = [];
  const [first, ...others] = Object.values(variants);
  if (!follows && others.every((color) => String(color) === String(first))) return typed("color", [...first]);
  if (keys.length > 1 && !["light", "dark"].includes(environment.colorScheme)) needs.push("colorScheme");
  if (follows && environment.accentColor !== "multicolor") needs.push('accentColor "multicolor"');
  const { contrast = "normal", level = "base" } = environment;
  if (!Object.hasOwn(CONTRASTS, contrast) || !Object.hasOwn(LEVELS, level)) needs.push("a known contrast and level");
  if (needs.length) return problem("The color depends on the environment: " + needs.join(" and "));
  const scheme = environment.colorScheme ?? "light";
  const tail = [CONTRASTS[contrast], LEVELS[level]].filter(Boolean);
  const candidates = [[scheme, ...tail], ...tail.map((part) => [scheme, part]), [scheme], ["light"]];
  // `dark/high/elevated` falls back to the contrast before the level.
  const found = candidates.map((parts) => variants[parts.join("/")]).find(Boolean);
  return found && typed("color", [...found]);
}

// --- Fonts ---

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

// --- Gradients ---

const gradientOf = (arg) => (arg && typeOf(arg.value) === "gradient" ? arg.value : undefined);
function gradient(colors, locations) {
  if (!Array.isArray(colors) || !colors.length || !colors.every(isColor)) return;
  return typed("gradient", { colors, stops: locations });
}
const unitPoint = (arg) =>
  isRecord(arg?.value) && [arg.value.x, arg.value.y].every((n) => finite(n) !== undefined)
    ? { x: arg.value.x.value, y: arg.value.y.value }
    : undefined;
// Every initializer takes a gradient, a list of colors or a list of stops.
function gradientFrom({ gradient: given, colors, stops }) {
  if (given) return gradientOf(given);
  if (colors) return gradient(colors.value, null)?.value;
  if (stops) return RECIPES.gradientStops({ stops })?.value;
}

// --- Recipes ---

const own = (args) => args.self;
const RECIPES = {
  // An argument that already is the value, such as `UIColor(cgColor:)`.
  same: ({ value }) => value && { ...value },
  rgb: ({ red, green, blue, alpha, space }) =>
    inSpace(space?.value ?? "sRGB", [red, green, blue].map(finite), alphaOf(alpha)),
  gray: ({ white, alpha, space }) => inSpace(space?.value ?? "sRGB", Array(3).fill(finite(white)), alphaOf(alpha)),
  hsb: ({ hue, saturation, brightness, alpha }) =>
    inSpace("sRGB", hsb(...[hue, saturation, brightness].map(finite)), alphaOf(alpha)),
  withAlpha: (args) => {
    const base = own(args)?.value;
    const alpha = finite(args.alpha);
    return isColor(base) && inUnit(alpha) ? typed("color", [...base.slice(0, 3), byte(alpha)]) : undefined;
  },
  timesAlpha: (args) => {
    const base = own(args)?.value;
    const alpha = finite(args.opacity);
    if (!isColor(base) || !inUnit(alpha)) return;
    return typed("color", [...base.slice(0, 3), Math.round(base[3] * alpha)]);
  },
  // SwiftUI mixes in Oklab ("perceptual") unless told to use the device space.
  mix: (args) => {
    const [a, b] = [own(args)?.value, args.with?.value];
    const share = finite(args.by);
    const space = args.in?.value ?? "perceptual";
    if (!isColor(a) || !isColor(b) || !inUnit(share) || a[3] !== 255 || b[3] !== 255) return;
    const between = (x, y) => x.map((n, i) => n + (y[i] - n) * share);
    const [x, y] = [a, b].map((c) => c.slice(0, 3).map((n) => n / 255));
    if (space === "device") return color([...between(x, y), 1]);
    if (space !== "perceptual") return;
    const lab = (rgb) => times(TO_LAB, times(TO_LMS, rgb.map(decode)).map(Math.cbrt));
    const linear = times(FROM_LMS, times(FROM_LAB, between(lab(x), lab(y))).map((n) => n ** 3));
    return color([...linear.map(encode), 1]);
  },
  byAppearance: ({ light, dark }, { environment }) => {
    if (!light || !dark) return;
    if (!["light", "dark"].includes(environment.colorScheme))
      return problem("The color depends on the environment: colorScheme");
    return environment.colorScheme === "dark" ? dark : light;
  },
  // The arguments themselves, under the names of the type's members.
  record: (args, { type }) => typed(type, args),
  textTab,
  // A record whose members all take one argument.
  uniform: ({ value }, { type, members }) =>
    value && typed(type, Object.fromEntries(members.map((name) => [name, value]))),
  union: ({ values }) => values && { value: values.value },
  list: ({ values }) => values && { value: values.value },
  textStyle: ({ style, design, weight }, { platform, environment }) =>
    textStyle(platform, style?.value, environment, {
      ...(optional(design) ? { design } : {}),
      ...(optional(weight) ? { weight, boldWeight: undefined } : {}),
    }),
  systemFont: (args, { platform }) => systemFont(platform, args),
  // A font with one trait changed.
  fontWith: (args, { set }) => {
    const base = own(args)?.value;
    if (typeOf(base) !== "font") return;
    if (args.isActive?.value === false) return { value: base };
    // Only text styles come in several leadings; a font of a given size stays as it is.
    if (set.leading)
      return base.textStyle
        ? font({ ...base, leading: gapWith(base.leading, base.textStyle.value, args.leading?.value) })
        : { value: base };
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
    const base = own(args)?.value;
    if (typeOf(base) !== "font") return;
    if (args.isActive?.value === false) return { value: base };
    if (!base.boldWeight) return problem("The bold weight of this font is not known");
    const { boldWeight, ...rest } = base;
    return font({ ...rest, weight: boldWeight });
  },
  scaleFont: (args) => {
    const base = own(args)?.value;
    const factor = finite(args.factor);
    if (typeOf(base) !== "font" || !(factor > 0) || base.size?.unit !== "dp") return;
    return font({ ...base, size: dp(base.size.value * factor), leading: gapAt(base.leading, factor) });
  },
  // A font for a descriptor. A size of 0 keeps the descriptor's own size (UIFont.h).
  descriptorFont: (args) => {
    const base = args.descriptor?.value;
    if (typeOf(base) !== "font" || args.size?.unit !== "dp" || !(args.size.value >= 0)) return;
    if (args.size.value === 0) return font(base);
    return font({ ...base, size: args.size, leading: gapAt(base.leading, args.size.value / base.size?.value) });
  },
  glassTint: (args) => {
    const base = own(args)?.value;
    return typeOf(base) === "glass" && args.color ? typed("glass", { ...base, tint: args.color }) : undefined;
  },
  gridFlexible: ({ minimum = dp(10), maximum = { value: "infinity" } }) => typed("gridSize", { flexible: { minimum, maximum } }),
  // A rounded rectangle whose corners are each a fixed radius or follow the container.
  // `corners` names the corners that each argument sets.
  cornerSet: (args, { corners, physical }) => {
    const set = {};
    for (const [name, targets] of Object.entries(corners)) {
      if (args[name] === undefined) continue;
      for (const target of targets) set[target] = args[name];
    }
    const names = physical ? PHYSICAL_CORNERS : LOGICAL_CORNERS;
    const styles = names.map((name) => set[name] ?? (physical ? undefined : { value: { concentric: { value: true } } }));
    if (!styles.every((style) => isRecord(style?.value))) return;
    if (styles.every(({ value }) => value.concentric?.value === true)) {
      const least = styles.map(({ value }) => optional(value.minimum) ?? dp(0));
      const plain = least.map((item) => (typeOf(item.value) === "cornerStyle" ? item.value.fixed : item));
      if (plain.some((item) => item?.unit !== "dp" || item.value !== plain[0].value)) return;
      if (args.isUniform?.value === true) return problem("Uniform concentric corners need the container's shape");
      return typed("concentricShape", { minimum: plain[0] });
    }
    if (styles.some(({ value }) => value.fixed?.unit !== "dp")) return problem("Fixed and concentric corners do not combine in the model");
    const radii = Object.fromEntries(names.map((name, k) => [name + "Radius", styles[k].value.fixed]));
    return typed("box", { kind: { value: "unevenRoundedRectangle" }, ...(physical ? { physical: { value: true } } : {}), ...radii });
  },
  // Half of the shorter side, up to a maximum. A radius larger than that is reduced to it.
  capsuleCorners: ({ maximumRadius }) => {
    const radius = optional(maximumRadius) ?? dp(9999);
    if (radius.unit !== "dp" || radius.value < 0) return;
    return typed("box", { kind: { value: "roundedRectangle" }, cornerRadius: radius });
  },
  // `UIImage.SymbolConfiguration` as one record. Settings add up, and the later one wins.
  symbolConfiguration: (args) => {
    const { self, other, font: given, textStyle: styled, paletteColors, hierarchicalColor, mode, ...rest } = args;
    const base = [self, other].filter(Boolean).map((arg) => (typeOf(arg.value) === "symbolConfiguration" ? arg.value : undefined));
    if (base.includes(undefined)) return;
    const members = Object.assign({}, ...base, rest);
    const from = given ?? styled;
    if (from) {
      if (typeOf(from.value) !== "font") return;
      members.pointSize = from.value.size;
      members.weight = from.value.weight ?? { value: "regular" };
    }
    if (hierarchicalColor) Object.assign(members, { mode: { value: "hierarchical" }, primary: hierarchicalColor });
    if (paletteColors) {
      const list = paletteColors.value;
      if (!Array.isArray(list) || !list.length || list.length > 3 || !list.every(isColor)) return;
      members.mode = { value: "palette" };
      ["primary", "secondary", "tertiary"].forEach((name, k) => list[k] && (members[name] = { value: list[k] }));
    }
    if (mode) members.mode = mode;
    return typed("symbolConfiguration", members);
  },
  affine: (args) => {
    const values = ["a", "b", "c", "d", "tx", "ty"].map((n) => finite(args[n]) ?? (args[n]?.unit === "dp" ? args[n].value : undefined));
    return values.includes(undefined) ? undefined : typed("matrix", values);
  },
  // CGAffineTransform.h: the new step comes before the receiver, `t' = step * t`.
  affineTranslate: (args) => affineStep(args, translation, ["translationX", "x"], ["y"], 0),
  affineScale: (args) => affineStep(args, scaling, ["scaleX", "x"], ["y"], 1),
  affineRotate: ({ self, rotationAngle, angle }) => {
    const turn = finite(rotationAngle ?? angle);
    return turn === undefined ? undefined : appendMatrix(self, rotation(turn, 0, 0, 1));
  },
  affineConcat: ({ self, t2 }) => RECIPES.matrixConcat({ a: self, b: t2 }),
  affineInvert: ({ self }) => RECIPES.matrixInvert({ t: self }),
  // `CGRect` from its numbers or from a point and a size.
  rect: ({ origin, size, ...rest }) => {
    const members = { ...origin?.value, ...size?.value, ...rest };
    const names = ["x", "y", "width", "height"];
    if (!names.every((name) => Number.isFinite(members[name]?.value))) return;
    return typed("rect", Object.fromEntries(names.map((name) => [name, pointValue(members[name])])));
  },
  matrixTranslate: (args) => matrixStep(args, translation, ["x", "y", "z"], 0),
  matrixScale: (args) => matrixStep(args, scaling, ["x", "y", "z"], 1),
  matrixRotate: (args) => {
    const angle = args.angle?.unit === "deg" ? (args.angle.value * Math.PI) / 180 : finite({ ...args.angle, unit: args.angle?.unit === "rad" ? undefined : args.angle?.unit });
    const axis = ["x", "y", "z"].map((n) => finite(args[n]));
    if (angle === undefined || axis.includes(undefined)) return;
    return appendMatrix(args.self, rotation(angle, ...axis));
  },
  matrixConcat: ({ a, b }) => {
    const [x, y] = [a, b].map((arg) => matrix16(arg?.value));
    return x && y ? typed("matrix", concat(x, y)) : undefined;
  },
  matrixInvert: ({ t }) => {
    const base = matrix16(t?.value);
    return base && typed("matrix", invert(base) ?? base);
  },
  matrixFrom: ({ m }) => {
    const base = matrix16(m?.value);
    return base && typed("matrix", base);
  },
  // `ProjectionTransform` keeps the rows and columns of x, y and w of a matrix.
  matrixProjection: ({ m }) => {
    const base = m === undefined ? identity() : matrix16(m.value);
    return base && typed("matrix", [0, 1, 3].flatMap((row) => [0, 1, 3].map((column) => base[row * 4 + column])));
  },
  matrix: (args) => {
    const values = [];
    for (let row = 1; row <= 4; row++) for (let column = 1; column <= 4; column++) values.push(finite(args["m" + row + column]));
    return values.includes(undefined) ? undefined : typed("matrix", values);
  },
  angle: ({ degrees, radians }) => {
    if (finite(degrees) !== undefined) return typed("angle", { degrees: { value: degrees.value } });
    if (finite(radians) !== undefined) return typed("angle", { degrees: { value: (radians.value * 180) / Math.PI } });
  },
  gradientColors: ({ colors }) => gradient(colors?.value, null),
  gradientStops: ({ stops }) => {
    if (!Array.isArray(stops?.value)) return;
    const items = stops.value.map((s) => (typeOf(s) === "stop" ? s : undefined));
    if (items.includes(undefined)) return;
    const locations = items.map((s) => finite(s.location));
    return locations.includes(undefined) ? undefined : gradient(items.map((s) => s.color?.value), locations);
  },
  linearGradient: (args) => {
    const [line, begin, end] = [gradientFrom(args), unitPoint(args.startPoint), unitPoint(args.endPoint)];
    return line && begin && end ? typed("linearGradient", { ...line, begin, end }) : undefined;
  },
  radialGradient: (args) => {
    const [line, center] = [gradientFrom(args), unitPoint(args.center)];
    if (!line || !center || args.startRadius?.unit !== "dp" || args.endRadius?.unit !== "dp") return;
    return typed("radialGradient", { ...line, center, startRadius: args.startRadius.value, endRadius: args.endRadius.value });
  },
  ellipticalGradient: (args) => {
    const [line, center] = [gradientFrom(args), args.center ? unitPoint(args.center) : { x: 0.5, y: 0.5 }];
    const [start, end] = [args.startRadiusFraction ?? { value: 0 }, args.endRadiusFraction ?? { value: 0.5 }].map(finite);
    if (!line || !center || start === undefined || end === undefined) return;
    return typed("ellipticalGradient", { ...line, center, startFraction: start, endFraction: end });
  },
  angularGradient: (args) => {
    const [line, center] = [gradientFrom(args), unitPoint(args.center)];
    const degrees = (arg) => (typeOf(arg?.value) === "angle" ? arg.value.degrees.value : undefined);
    const start = args.angle ? degrees(args.angle) : args.startAngle ? degrees(args.startAngle) : 0;
    const end = args.startAngle || args.endAngle ? degrees(args.endAngle) : start + 360;
    if (!line || !center || start === undefined || end === undefined) return;
    return typed("angularGradient", { ...line, center, startAngle: start, endAngle: end });
  },
  // The points are shares of the box, row by row.
  meshGradient: ({ width, height, points, bezierPoints, locations, colors, resolvedColors, background, smoothsColors, colorSpace }) => {
    const value = {
      width: finite(width),
      height: finite(height),
      points: meshPoints({ points: points?.value, bezierPoints: bezierPoints?.value, locations: locations?.value }),
      colors: (colors ?? resolvedColors)?.value,
      background: background?.value ?? [0, 0, 0, 0],
      smoothsColors: smoothsColors?.value !== false,
      colorSpace: colorSpace?.value ?? "device",
    };
    const sizes = [value.width, value.height].every((n) => Number.isInteger(n) && n >= 2 && n <= 65);
    if (!sizes || ![value.points, value.colors].every(Array.isArray)) return;
    if (!value.points.every(({ x, y }) => [x, y].every(Number.isFinite))) return;
    if (![...value.colors, value.background].every(isColor)) return;
    if (!["device", "perceptual"].includes(value.colorSpace)) return;
    return typeof meshLayers(value) === "string" ? undefined : typed("meshGradient", value);
  },
  imagePaint: ({ image, _: plain, sourceRect, scale }) =>
    typed("imagePaint", {
      image: (image ?? plain)?.value,
      part: sourceRect ? sourceRect.value : { x: 0, y: 0, width: 1, height: 1 },
      scale: scale ? finite(scale) : 1,
    }),
  shape: (args, { shape }) => {
    const { cornerSize, cornerRadii, ...rest } = args;
    const members = { ...rest };
    if (cornerSize) {
      const { width, height } = cornerSize.value ?? {};
      if (!width || width.value !== height?.value || width.unit !== height.unit)
        return problem("A corner with two different radii has no recorded curve");
      members.cornerRadius = width;
    }
    if (cornerRadii) {
      if (typeOf(cornerRadii.value) !== "cornerRadii") return;
      for (const name of LOGICAL_CORNERS) members[name + "Radius"] = cornerRadii.value[name] ?? dp(0);
    }
    // A circle or ellipse lies inside its box; the other shapes keep the box.
    return typed(["circle", "ellipse"].includes(shape) ? "inscribed" : "box", { kind: { value: shape }, ...members });
  },
};

const LOGICAL_CORNERS = ["topLeading", "topTrailing", "bottomTrailing", "bottomLeading"];
const PHYSICAL_CORNERS = ["topLeft", "topRight", "bottomRight", "bottomLeft"];

const pointValue = (arg) => (arg.unit === undefined ? dp(arg.value) : arg);
function affineStep(args, make, xNames, yNames, third) {
  const read = (names) => names.map((name) => args[name]).find(Boolean)?.value;
  const [x, y] = [read(xNames), read(yNames)];
  if (!Number.isFinite(x) || !Number.isFinite(y)) return;
  return appendMatrix(args.self, make(x, y, third));
}
const matrix16 = (value) =>
  Array.isArray(value) && typeOf(value) === "matrix"
    ? value.length === 16
      ? value
      : [value[0], value[1], 0, 0, value[2], value[3], 0, 0, 0, 0, 1, 0, value[4], value[5], 0, 1]
    : undefined;
// The receiver's matrix is applied after the new step: `CATransform3DTranslate(t, …)` is
// `t' = translate(…) * t` (CATransform3D.h).
function appendMatrix(self, step) {
  const base = self === undefined ? identity() : matrix16(self.value);
  return base && typed("matrix", concat(step, base));
}
function matrixStep(args, make, names, fallback) {
  const values = names.map((n) => (args[n] === undefined ? fallback : args[n].unit === "dp" ? args[n].value : finite(args[n])));
  return values.includes(undefined) ? undefined : appendMatrix(args.self, make(...values));
}

// --- The tables ---

const entries = new Map();
function define(input, entry) {
  if (entries.has(input)) throw new Error("Duplicate native value " + input);
  entries.set(input, entry);
}
for (const group of apple.platforms)
  for (const platform of group.platforms) {
    const at = (path) => platform + "/" + path;
    for (const { type, names } of group.cases ?? [])
      for (const name of names) define(at(type + "." + name), { constant: name });
    for (const { inputs, values, unit, type } of group.constants ?? []) {
      for (const [path, value] of Object.entries(values ?? {})) define(at(path), { constant: value, unit, type });
      for (const path of inputs ?? []) define(at(path), { constant: null, unit, type });
    }
    for (const { make, inputs, args, given, each, ...options } of group.makers ?? []) {
      if (!Object.hasOwn(RECIPES, make)) throw new Error("Unknown value recipe " + make);
      for (const path of inputs ?? []) define(at(path), { make, args, given, options });
      // Names that differ only in what they give the recipe.
      for (const [path, own] of Object.entries(each ?? {})) define(at(path), { make, args, given: { ...given, ...own }, options });
    }
    // Other names of the same value.
    for (const [path, of] of Object.entries(group.same ?? {})) define(at(path), { same: of });
  }
for (const [platform, { colors, accentDependent = [], numbers }] of Object.entries(measured.platforms)) {
  const lists = new Map();
  for (const [path, variants] of Object.entries(colors)) {
    const entry = { variants, follows: accentDependent.includes(path) };
    const index = /^(.*)\[(\d+)\]$/.exec(path);
    if (!index) define(platform + "/" + path, entry);
    else lists.set(index[1], [...(lists.get(index[1]) ?? []), entry]);
  }
  for (const [path, list] of lists) define(platform + "/" + path, { list });
  for (const [path, value] of Object.entries(numbers))
    if (value < 1e6 && value > 1e-6) define(platform + "/" + path, { constant: value, unit: "dp" });
}

export const nativeValues = entries;

function resolveNode({ api, args = {} }, platform, environment, depth) {
  const entry = entries.get(throughFamilies(platform + "/" + api, (name) => entries.has(name)));
  if (entry?.same) return resolveNode({ api: entry.same, args }, platform, environment, depth + 1);
  if (!entry) return problem("Unknown SDK value " + api);
  if (entry.variants) return variantOf(entry.variants, environment, entry.follows);
  if (entry.list) {
    const items = entry.list.map(({ variants, follows }) => variantOf(variants, environment, follows));
    return items.find(({ value }) => problemOf(value)) ?? { value: items.map(({ value }) => value) };
  }
  if (!entry.make) {
    const value = structuredClone(entry.constant);
    return entry.type ? typed(entry.type, resolveIn(value, platform, environment, depth + 1), entry.unit) : { value, unit: entry.unit };
  }
  if (!isRecord(args)) return problem("Unreadable arguments of " + api);
  const given = {};
  for (const [name, arg] of Object.entries(args)) {
    if (!hasOnly(arg, ["value", "unit"]) || !Object.hasOwn(arg, "value")) return problem("Unreadable arguments of " + api);
    const resolved = resolveArg(arg, platform, environment, depth + 1);
    const reason = problemOf(resolved.value);
    if (reason) return problem(reason);
    given[name] = resolved;
  }
  // The recipe's parameter names, where the declaration uses others.
  const named = { ...given };
  for (const [parameter, name] of Object.entries(entry.args ?? {})) {
    delete named[name];
    if (given[name] !== undefined) named[parameter] = given[name];
  }
  for (const [parameter, value] of Object.entries(entry.given ?? {}))
    named[parameter] ??= isRecord(value) && Object.hasOwn(value, "value") ? { ...value } : { value };
  // A literal number that stands for a length.
  for (const parameter of entry.options.points ?? [])
    if (finite(named[parameter]) !== undefined) named[parameter] = dp(named[parameter].value);
  return RECIPES[entry.make](named, { ...entry.options, platform, environment }) ?? problem("Unresolved arguments of " + api);
}

function resolveArg(arg, platform, environment, depth) {
  if (isRecord(arg.value) && typeof arg.value.api === "string" && arg.unit === undefined) {
    if (depth > 16 || !hasOnly(arg.value, ["api", "args"])) return problem("Unreadable SDK value");
    return resolveNode(arg.value, platform, environment, depth);
  }
  return { ...arg, value: resolveIn(arg.value, platform, environment, depth) };
}

function resolveIn(value, platform, environment, depth) {
  if (depth > 16 || value === null || typeof value !== "object") return value;
  if (typeOf(value) !== undefined || problemOf(value) !== undefined) return value;
  const inner = (item) => {
    if (isRecord(item) && typeof item.api === "string" && !Object.hasOwn(item, "value"))
      return resolveArg({ value: item }, platform, environment, depth + 1).value;
    if (isRecord(item) && Object.hasOwn(item, "value") && hasOnly(item, ["value", "unit"]))
      return resolveArg(item, platform, environment, depth + 1);
    return resolveIn(item, platform, environment, depth + 1);
  };
  if (Array.isArray(value)) {
    const items = value.map(inner);
    return items.find((item) => problemOf(item)) ?? items;
  }
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, inner(item)]));
}

/** Fills in the arguments a call leaves out, from the defaults of the declaration. */
export function withDeclared(fact, declared) {
  if (!declared || fact.unit !== undefined) return fact;
  const { value } = fact;
  const none = value === undefined || value === null;
  if (!none && (!isRecord(value) || typeOf(value) !== undefined || value.api !== undefined)) return fact;
  const given = Object.keys(value ?? {});
  const left = Object.entries(declared).filter(([name]) => !given.some((key) => key === name || key.startsWith(name + ".")));
  return left.length ? { ...fact, value: { ...value, ...structuredClone(Object.fromEntries(left)) } } : fact;
}

const mentionsApi = (value, depth = 0) =>
  value !== null && typeof value === "object" && depth < 24
    ? typeof value.api === "string" || Object.values(value).some((item) => mentionsApi(item, depth + 1))
    : false;

// Replaces every named value inside the facts of one element. A fact without one is
// returned as it is.
export function resolveValues(facts) {
  return facts.map((fact) => {
    if (!mentionsApi(fact.value)) return fact;
    const { value, unit } = resolveArg({ value: fact.value, unit: fact.unit }, fact.platform, fact.environment ?? {}, 0);
    const next = { ...fact, value };
    if (unit === undefined) delete next.unit;
    else next.unit = unit;
    return next;
  });
}

// A font record names its size `size`, which UIKit calls `pointSize`. Members the entry does
// not read are dropped only when they say nothing beyond the entry's own members.
function fontArguments(record, known) {
  const { boldWeight, size, textStyle: _, ...rest } = record;
  const name = known.has("size") || !known.has("pointSize") ? "size" : "pointSize";
  return {
    ...(size ? { [name]: size } : {}),
    ...rest,
    ...(boldWeight && known.has("boldWeight") ? { boldWeight } : {}),
  };
}

// Fits a resolved value to the arguments an entry reads: a member of a structure becomes
// `insets.top`, and a value whose kind the entry tells apart becomes `style.color`. A lone
// structure passes its members, or itself under the one argument the entry names by kind.
export function fitArguments(fact, known) {
  if (problemOf(fact.value)) return fact;
  // One path for two overloads: a plain length is the call that takes the length.
  if (known?.has("length") && fact.unit !== undefined && fact.path?.endsWith("(_:)"))
    return { ...fact, value: { length: { value: fact.value, unit: fact.unit } }, unit: undefined };
  if (known === undefined || fact.unit !== undefined || !isRecord(fact.value)) {
    const type = typeOf(fact.value);
    if (known && type && fact.unit === undefined) {
      const name = [...known].find((field) => field === type || field.endsWith("." + type));
      if (name) return { ...fact, value: { [name]: { value: fact.value } } };
    }
    return fact;
  }
  // The one argument of a call that the entry reads as its members.
  const [[only, lone] = [], ...more] = Object.entries(fact.value);
  if (!more.length && typeOf(lone?.value) === "font" && ![...known].some((field) => field.split(".")[0] === only))
    return fitArguments({ ...fact, value: lone.value }, known);
  if (typeOf(fact.value) === "font") return { ...fact, value: fontArguments(fact.value, known) };
  const flat = {};
  const reads = (name) => [...known].some((field) => field.startsWith(name + "."));
  const add = (name, arg) => {
    const type = typeOf(arg?.value) ?? (isColor(arg?.value) ? "color" : undefined);
    if (!known.has(name) && type && known.has(name + "." + type)) flat[name + "." + type] = arg;
    else if ((known.has(name) ? !type && reads(name) : type || reads(name)) && isRecord(arg.value) && Object.values(arg.value).every((v) => isRecord(v) && Object.hasOwn(v, "value")))
      for (const [member, item] of Object.entries(arg.value)) add(name + "." + member, item);
    else {
      // A plain value under a name whose one member the entry reads, such as six numbers.
      const members = known.has(name) || isRecord(arg?.value) ? [] : [...known].filter((field) => field.startsWith(name + "."));
      flat[members.length === 1 ? members[0] : name] = arg;
    }
  };
  const type = typeOf(fact.value);
  const whole = type && [...known].find((field) => field === type || field.endsWith("." + type));
  if (whole || (type && reads(type))) add(whole ?? type, { value: fact.value });
  else for (const [name, arg] of Object.entries(fact.value)) add(name, arg);
  return { ...fact, value: flat };
}

// Why a fact could not be resolved, when one of its values says so.
export function factProblem(fact) {
  const own = problemOf(fact.value);
  if (own) return own;
  if (isRecord(fact.value))
    for (const arg of Object.values(fact.value)) {
      const reason = problemOf(arg?.value);
      if (reason) return reason;
    }
}
