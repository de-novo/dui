// Values of Android views and Jetpack Compose whose model property holds a small structure of
// its own: size lists, shadow strengths, edge sets, blur ramps, lights and list bullets.
import { hasOnly } from "./native-shapes.mjs";

export const NOTHING = Symbol("sets nothing");

const word = (value) => ({ kind: "keyword", value });
const quoted = (text) => word(JSON.stringify(text));
const tidy = (n) => Number(n.toFixed(6)) + 0;
const bare = (field) =>
  field && typeof field === "object" && "value" in field ? field.value : field;
const number = (field) => (Number.isFinite(bare(field)) ? tidy(bare(field)) : undefined);
const UNITS = ["dp", "px", "sp"];
/** A length in the pixels of density 1, which `dp`, `sp` and `px` all count there. */
const pixels = (field) =>
  field && UNITS.includes(field.unit) && Number.isFinite(field.value) ? tidy(field.value) : undefined;
const whole = (parts) => (parts.includes(undefined) ? undefined : parts.join(" "));

/** `autoSizePresetSizes`: the text sizes that a view may choose from. */
export function textSizes(value, unit) {
  if (unit !== undefined || !Array.isArray(value) || !value.length) return;
  const sizes = value.map(pixels);
  if (sizes.some((size) => !(size > 0))) return;
  return quoted([...new Set(sizes)].sort((a, b) => a - b).join(" "));
}

/** `ambientShadowAlpha` and `spotShadowAlpha`: how strong the theme makes a part of the
 * shadow. The model's shadow has the strength `base`, which a translucent black weakens. A
 * color of the outline would have to be multiplied, so the two together stay open. */
export function shadowAlpha(value, unit, { base, color, siblings }) {
  if (unit !== undefined || !(value >= 0 && value <= base) || siblings?.(color)) return;
  const alpha = Math.round((255 * value) / base);
  return { kind: "color", value: "#000000" + alpha.toString(16).padStart(2, "0") };
}

const EDGES = ["top", "bottom", "start", "end"];
/** `scrollIndicators`: the edges that show a line while content goes on past them. */
export function edgeLines(value, unit, { direction }) {
  if (unit !== undefined) return;
  const names = [value].flat().flatMap((name) => (typeof name === "string" ? name.split("|") : [undefined]));
  if (names.length === 1 && names[0] === "none") return word("none");
  const sides = { ltr: { left: "start", right: "end" }, rtl: { left: "end", right: "start" } };
  const both = names.includes("left") && names.includes("right") ? sides.ltr : {};
  const edges = names.map((name) => (EDGES.includes(name) ? name : (sides[direction] ?? both)[name]));
  if (!edges.length || edges.includes(undefined)) return;
  return word(EDGES.filter((edge) => edges.includes(edge)).join(" "));
}

/** `shiftDrawingOffsetForStartOverhang`, which only acts with `useBoundsForWidth`. */
export function shiftedInk(value, unit, { siblings }) {
  if (unit !== undefined || typeof value !== "boolean") return;
  return value && siblings?.("Android/R.attr.useBoundsForWidth")?.value === true
    ? word("ink-shifted")
    : NOTHING;
}

/** Compose `OffsetEffect`: the layer's content drawn aside, in pixels. */
export function layerOffset(value, unit) {
  if (unit !== undefined || value === null || !value.offset) return NOTHING;
  const [x, y] = [number(value.offset.x), number(value.offset.y)];
  if (x === undefined || y === undefined) return;
  const px = (n) => ({ value: n, unit: "px" });
  return { kind: "transforms", operations: [{ translate: { x: px(x), y: px(y) } }] };
}

// --- Blur ramps ---

const LINES = { vertical: "0 0 0 1", horizontal: "0 0 1 0" };
const place = (field) => {
  const [x, y] = [pixels(bare(field)?.x), pixels(bare(field)?.y)];
  return x === undefined || y === undefined ? undefined : `${x}px ${y}px`;
};
const RAMPS = {
  linear: ({ line, start, end }) => (line ? LINES[line] : whole([place(start), place(end)])),
  radial: ({ center, radius }) => {
    const reach = pixels(radius);
    return whole([
      center ? place(center) : "0.5 0.5",
      radius ? (reach > 0 ? `${reach}px` : undefined) : "auto",
    ]);
  },
};
/** Compose `BlurRadiusSpec`: a radius for each place along a line or out from a point. Its
 * shader takes half the radius as the standard deviation (`BlurShaders.kt`). A uniform blur
 * is a filter. */
export function blurRamp(value, unit, { backdrop }) {
  if (unit !== undefined && !UNITS.includes(unit)) return;
  if (value === null || !Object.hasOwn(value, "type")) return NOTHING;
  if (!Object.hasOwn(RAMPS, value.type)) return;
  const given = bare(value.stops) ?? [
    { fraction: 0, radius: value.startRadius },
    { fraction: 1, radius: value.endRadius },
  ];
  const head = whole([value.type, RAMPS[value.type](value)]);
  if (!head || !Array.isArray(given) || given.length < 2 || given.length > 16) return;
  const stops = given.map((stop) => [number(stop.fraction), pixels(stop.radius)]);
  if (!stops.every(([at, radius]) => at !== undefined && radius >= 0)) return;
  const steps = stops.sort((a, b) => a[0] - b[0]).map(([at, radius]) => `${at} ${tidy(radius / 2)}`);
  return quoted((backdrop ? "backdrop " : "") + [head, ...steps].join(", "));
}

// --- Lights ---

const radians = (degrees) => (degrees * Math.PI) / 180;
/** The members that `DirectionalLight.fromAngles` and `SpotLight.fromAngles` compute. */
export function lightFromAngles(light) {
  const [plane, up] = [number(light.planeAngleDegrees), number(light.elevationDegrees)];
  if (light.planeAngleDegrees === undefined) return light;
  if (plane === undefined || up === undefined) return;
  const across = Math.cos(radians(up));
  const [x, y] = [Math.cos(radians(plane)), Math.sin(radians(plane))];
  if (light.type === "distant")
    return { ...light, directionX: tidy(across * x), directionY: tidy(across * y), directionZ: tidy(Math.sin(radians(up))) };
  const height = number(light.elevation);
  if (!(up > 0 && up <= 90) || height === undefined) return;
  const reach = (height * across) / Math.sin(radians(up));
  return { ...light, targetOffset: { x: tidy(-reach * x), y: tidy(-reach * y) } };
}

/** `SurfaceMaterial.diffuse(…).specular(…)`: each call keeps what the one before it set. */
export const chainedMaterial = (value) => {
  const { base, ...own } = value;
  return base ? { ...chainedMaterial(base), ...own } : own;
};

// --- Bullets ---

const round = (shape) =>
  shape === "CircleShape" ||
  (shape?.shape === "RoundedCornerShape" &&
    (shape.corners === 50 || Object.values(shape.corners ?? {}).every((c) => c.unit === "percent" && c.value >= 50)));
/** The shape of a `Bullet`: a filled circle or square, or a circle with a hairline. */
export function bulletShape({ shape, drawStyle = { value: "Fill" } }) {
  const [form, style] = [bare(shape), bare(drawStyle)];
  if (style === "Fill") return round(form) ? word("disc") : form === "RectangleShape" ? word("square") : undefined;
  const line = hasOnly(style, ["width"]) && pixels(style.width);
  return round(form) && line === 1 ? word("circle") : undefined;
}

/** The side of a `Bullet`. The model's markers are as wide as they are high. */
export function bulletSize({ width, height }) {
  if (width.value !== height.value || width.unit !== height.unit) return;
  return ["em", "sp"].includes(width.unit) && width.value >= 0 ? { kind: "length", ...width } : undefined;
}

/** Where the text of an item starts: at the indentation, or further in when the bullet and its
 *  padding do not fit there. Two units cannot be compared without the font. */
export function bulletIndent({ indentation, width, padding }) {
  const units = new Set([indentation, width, padding].map(({ unit }) => unit));
  if (units.size !== 1 || !["em", "sp"].includes(indentation.unit)) return;
  return { kind: "length", value: Math.max(indentation.value, width.value + padding.value), unit: indentation.unit };
}

/** A `Bullet.alpha`, whose default `NaN` keeps that of the text. */
export const bulletAlpha = (value, unit) =>
  unit !== undefined ? undefined : value === null || Number.isNaN(value) ? NOTHING : value >= 0 && value <= 1 ? { kind: "number", value } : undefined;

/** The width or the round cap of a Compose `Stroke`. */
export function strokePart(value, unit, { aspect }) {
  if (unit !== undefined || !hasOnly(value, ["width", "cap"]) || !pixels(value.width)) return;
  if (aspect === "width") return { kind: "length", ...value.width };
  const caps = { Butt: "butt", Round: "round", Square: "square" };
  return Object.hasOwn(caps, bare(value.cap) ?? "Butt") ? word(caps[bare(value.cap) ?? "Butt"]) : undefined;
}


export const OPEN_ANDROID_KINDS = {
  textSizes,
  shadowAlpha,
  edgeLines,
  shiftedInk,
  layerOffset,
  blurRamp,
  bulletShape,
  bulletSize,
  bulletIndent,
  bulletAlpha,
  strokePart,
};
