// Defaults of Flutter widgets that calculate a place, a size or a layer from what stands around
// them: the place of a tooltip and of a magnifier, the density of a button, the layer of a
// blurred backdrop, the order of the cells of a table that scrolls both ways.
//
// Facts: the Flutter framework (BSD-3-Clause),
// https://github.com/flutter/flutter/tree/master/packages/flutter/lib/src
// (painting/geometry.dart, cupertino/magnifier.dart, cupertino/menu_anchor.dart,
// material/theme_data.dart, material/button.dart, material/menu_anchor.dart,
// widgets/two_dimensional_viewport.dart, rendering/editable.dart).
import { plainFields } from "./fact-fields.mjs";
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const length = (value) => ({ value, unit: "dp" });
const clamp = (value, least, most) => Math.min(Math.max(value, least), most);
const STEP = 4;
const MAGNIFIER = 80;
const TOOLTIP_MARGIN = 10;
const SIDES = ["left", "right", "top", "bottom", "start", "end"];
// `BlendMode` of dart:ui by the names of the model; a name that both share is not here.
const BLENDS = {
  srcOver: "normal", src: "source", dst: "destination", srcIn: "source-in", dstIn: "destination-in", srcOut: "source-out", dstOut: "destination-out",
  srcATop: "source-atop", dstATop: "destination-atop", dstOver: "destination-over", colorDodge: "color-dodge", colorBurn: "color-burn", hardLight: "hard-light", softLight: "soft-light",
};
const SAME_BLENDS = ["clear", "xor", "plus", "modulate", "screen", "overlay", "darken", "lighten", "difference", "exclusion", "multiply", "hue", "saturation", "color", "luminosity"];

const keyword = (property, value) => ({ property, value: { kind: "keyword", value } });
const sizeOf = (size, what) => ({ width: numberOf(size?.width, `the width of ${what}`), height: numberOf(size?.height, `the height of ${what}`) });

/** The insets with more or less room at each side, never below zero. */
function widened(insets, { dx, dy }) {
  const more = (side) => (side === "top" || side === "bottom" ? dy : dx);
  const given = Object.fromEntries(SIDES.filter((side) => insets[side] !== undefined).map((side) => [side, numberOf(insets[side], side)]));
  const names = "start" in given || "end" in given ? ["start", "end", "top", "bottom"] : ["left", "right", "top", "bottom"];
  return Object.fromEntries(names.map((side) => [side, length(Math.max((given[side] ?? 0) + more(side), 0))]));
}

export const flutterDefaultRules = {
  /** Below or above the target, where the tooltip fits, and never outside the margin. */
  tooltipPlace({ rule, given, like }) {
    const target = given("target");
    const at = { x: numberOf(target?.dx, "target.dx"), y: numberOf(target?.dy, "target.dy") };
    const own = sizeOf(given("tooltipSize"), "the tooltip");
    const room = sizeOf(given("overlaySize"), "the overlay");
    const gap = numberOf(given("verticalOffset") ?? 0, "verticalOffset");
    const fitsBelow = at.y + gap + own.height <= room.height - TOOLTIP_MARGIN;
    const fitsAbove = at.y - gap - own.height >= TOOLTIP_MARGIN;
    const isBelow = fitsAbove === fitsBelow ? given("preferBelow") !== false : fitsBelow;
    const top = isBelow ? Math.min(at.y + gap, room.height - TOOLTIP_MARGIN) : Math.max(at.y - gap - own.height, TOOLTIP_MARGIN);
    const free = room.width - own.width;
    const left = free <= 2 * TOOLTIP_MARGIN ? free / 2 : clamp(at.x - own.width / 2, TOOLTIP_MARGIN, free - TOOLTIP_MARGIN);
    return { gives: [like(`${rule.gives}.left`, left, { unit: "dp" }), like(`${rule.gives}.top`, top, { unit: "dp" })] };
  },

  /** The loupe over the finger, kept inside the sides of the screen. */
  magnifierPlace({ rule, read, around, like }) {
    const edge = numberOf(read.at(-1).value, "horizontalScreenEdgePadding");
    const finger = numberOf(around(rule.finger, "where the finger is")?.dx, `${rule.finger}.dx`);
    const width = numberOf(around(rule.screen, "the width of the screen")?.width, `${rule.screen}.width`);
    const free = finger - MAGNIFIER / 2;
    return { gives: [like(rule.gives, free < edge ? edge : Math.min(free, width - edge - MAGNIFIER), { unit: "dp" })] };
  },

  /** The middle of a part at a place of the room for it, and the part inside that room. */
  middleAt({ rule, read, around, like }) {
    const { value, direction } = read.at(-1);
    const room = sizeOf(around(rule.room, "the room for the part"), "the room for the part");
    const own = sizeOf(around(rule.own, "the size of the part"), "the part");
    const across = value?.x ?? value?.start;
    if (value?.start !== undefined && !["ltr", "rtl"].includes(direction)) throw new Missing("It depends on the text direction, and the facts do not include it");
    const turn = value?.start !== undefined && direction === "rtl" ? -1 : 1;
    const place = (bias, side) => clamp((room[side] / 2) * (1 + bias) - own[side] / 2, 0, room[side] - own[side]);
    const left = place(turn * numberOf(across, "x"), "width");
    return { gives: [like(`${rule.gives}.left`, left, { unit: "dp", on: rule.on }), like(`${rule.gives}.top`, place(numberOf(value?.y, "y"), "height"), { unit: "dp", on: rule.on })] };
  },

  /** Four pixels more or less for each step of density: the least size and the padding. */
  denser({ rule, read, facts, like }) {
    const { horizontal = 0, vertical = 0 } = plainFields(read.at(-1).value) ?? {};
    const dx = numberOf(horizontal, "horizontal") * STEP;
    const dy = numberOf(vertical, "vertical") * STEP;
    const padding = facts.findLast(({ path }) => path === rule.padding);
    const limits = facts.findLast(({ path }) => path === rule.limits);
    if (!padding?.value) throw new Missing(`It depends on the padding, and the facts do not include ${rule.padding}`);
    const wide = widened(padding.value, rule.onlyWider ? { dx: Math.max(dx, 0), dy: 0 } : { dx, dy });
    const { width, height, ...limit } = limits?.value ?? {};
    const own = { minWidth: width, minHeight: height, ...limit };
    const least = (name, more) => ({ [name]: length(Math.max(numberOf(own[name] ?? rule.least?.[name] ?? 0, name) + more, 0)) });
    const box = { ...limit, ...least("minWidth", dx), ...least("minHeight", dy) };
    return {
      gives: [like(rule.gives.limits, box), like(rule.gives.padding, wide)],
      change: (fact) => (fact === padding || fact === limits ? { ...fact, dropped: true } : fact),
    };
  },

  /** The blurred backdrop as a layer of its own, which the blend mode puts under the child. */
  filterLayer({ rule, read, facts, like }) {
    const mode = read.at(-1).value;
    const blend = BLENDS[mode] ?? (SAME_BLENDS.includes(mode) ? mode : undefined);
    if (!blend) throw new Missing(`No blend mode of the model is ${mode} between a layer and what lies under it`);
    const filter = facts.findLast(({ path }) => rule.filters.includes(path));
    if (!filter) throw new Missing(`It depends on the filter, and the facts do not include ${rule.filters[0]}`);
    if (blend === "normal") return {};
    const inside = ["left", "top", "right", "bottom"].map((side) => like(`widgets.Positioned.${side}`, 0, { unit: "dp", on: "filter" }));
    return {
      gives: [{ ...filter, on: "filter" }, like("model", undefined, { on: "filter", model: keyword("blendMode", blend) }), ...inside],
      change: (fact) => (fact === filter ? { ...fact, dropped: true } : fact),
    };
  },

  /** A border that the child covers. The outline of the model lies over the child already. */
  borderLayer({ rule, read, facts, like }) {
    const shape = facts.findLast(({ path }) => path === rule.shape);
    if (read.at(-1).value !== false || !plainFields(shape?.value)?.side) return {};
    const outline = Object.fromEntries(Object.entries(shape.value).filter(([name]) => name.split(".")[0] !== "side"));
    const inside = ["left", "top", "right", "bottom"].map((edge) => like(`widgets.Positioned.${edge}`, 0, { unit: "dp", on: "border" }));
    return {
      gives: [like(rule.gives, shape.value, { on: "border" }), ...inside, like("model", undefined, { on: "border", model: { property: "zIndex", value: { kind: "number", value: -1 } } })],
      change: (fact) => (fact === shape ? { ...fact, value: outline } : fact),
    };
  },

  /** The text of the field in the other color while the finger moves the cursor. */
  leftCursor({ rule, read, around, like }) {
    if (around(rule.moves, "whether the finger moves the cursor") !== true) return {};
    return { gives: [like(rule.gives, read.at(-1).value)] };
  },

  /** An image that keeps its colors, or one in the color of the icons around it. */
  iconColors({ rule, read, near, around, like }) {
    if (read.at(-1).value === true || near("color") !== undefined) return {};
    return { gives: [like(rule.gives, around(rule.color, "the color of the icons around it"))] };
  },

  /** The cells of a table that scrolls both ways, in the order in which they are painted. */
  cellOrder({ rule, read, around, like }) {
    const [column, row] = rule.cell.map((name) => numberOf(around(name, "the place of the cell"), name));
    const [columns, rows] = rule.last.map((name) => numberOf(around(name, "the number of the cells"), name) + 1);
    const order = read.at(-1).value === "horizontal" ? column * rows + row : row * columns + column;
    return { gives: [like("model", undefined, { on: rule.on, model: { property: "zIndex", value: { kind: "number", value: order } } })] };
  },

  /** The corners of the display in logical pixels, on the page that a back gesture moves. */
  displayCorners({ rule, read, around, like }) {
    const { value } = read.at(-1);
    if (value === null) return {};
    const scale = numberOf(around(rule.ratio, "the pixels of a point"), rule.ratio);
    const corners = plainFields(value);
    const radii = ["topLeft", "topRight", "bottomRight", "bottomLeft"].flatMap((name) => ["x", "y"].map((axis) => [`${name}.${axis}`, length(numberOf(corners[name], name) / scale)]));
    return { gives: [like(rule.gives, Object.fromEntries(radii), { on: rule.on })] };
  },

  /** The first family that the device has, for the line that every line of the text keeps. */
  strutFont({ rule, read, around }) {
    const fact = read.at(-1);
    const { fontFamily, fontFamilyFallback: others, ...style } = fact.value ?? {};
    const families = [fontFamily, ...(plainFields(others) ?? [])].map(plainFields);
    if (families.length < 2) return { gives: [fact] };
    const installed = around(rule.fonts, "the fonts of the app and of the device");
    const found = families.find((family) => installed.includes(family));
    return { gives: [{ ...fact, value: { ...style, ...(found ? { fontFamily: { value: found } } : {}) } }] };
  },
};
