// Options of Material widgets of Flutter that take a color or a room from their theme: the text
// of a button, the room of a row of buttons, the shadow of a menu, the check of a chip, the line
// under a tab, and an app bar that content lies under.
//
// Facts: the Flutter framework (BSD-3-Clause),
// https://github.com/flutter/flutter/tree/master/packages/flutter/lib/src/material
// (button_theme.dart, button_bar.dart, dropdown.dart, shadows.dart, chip.dart, tabs.dart,
// app_bar.dart, theme_data.dart).
import { plainFields } from "./fact-fields.mjs";
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const length = (value) => ({ value, unit: "dp" });
const WHITE = [255, 255, 255, 255];
const BLACK = [0, 0, 0, 255];
const BLACK_87 = [0, 0, 0, 0xdd];
const CHECK_ALPHA = 0xde;
const DARKEST_LIGHT = 0.15;
const BAR_UNIT = 4;
const SCROLLED_ELEVATION = 3;

const colorOf = (value, what) => {
  if (!Array.isArray(value) || value.length !== 4) throw new Missing(`${what} is not a color`);
  return value;
};
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** How light a color looks, from 0 to 1 (`Color.computeLuminance`). */
function luminance([red, green, blue]) {
  const [r, g, b] = [red, green, blue].map((part) => part / 255).map((part) => (part <= 0.03928 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Whether the text on a color is white (`ThemeData.estimateBrightnessForColor`). */
const isDarkColor = (color) => (luminance(color) + 0.05) ** 2 <= DARKEST_LIGHT;

/** The nearest statement about an argument: the widget's own, then that of each theme. */
const nearest = (read, names) => names.map((name) => read.findLast(({ path }) => path === name)?.value).find((value) => value !== undefined && value !== null);

export const flutterButtonRules = {
  /** The text, the padding and the corners of a button, by the text theme around it. */
  buttonText({ rule, read, near, around, like }) {
    const theme = lastName(nearest(read, rule.themes)) ?? "normal";
    if (!Object.hasOwn(rule.rooms, theme)) throw new Missing(`${theme} is not a text theme of a button`);
    const scheme = plainFields(nearest(read, [rule.scheme])) ?? {};
    const role = (name, what) => scheme[name] ?? around(`${rule.colors}.${name}`, what);
    const isDark = () => lastName(nearest(read, [rule.brightness]) ?? role("brightness", "whether the theme is light or dark")) === "dark";
    const textColor = () => {
      if (theme === "accent") return colorOf(role("secondary", "the secondary color of the theme"), "secondary");
      if (theme === "normal") return isDark() ? WHITE : BLACK_87;
      const fill = near("color");
      return (fill ? isDarkColor(colorOf(fill, "color")) : isDark()) ? WHITE : BLACK;
    };
    const { padding, radius } = rule.rooms[theme];
    const corners = Object.fromEntries(["topLeft", "topRight", "bottomRight", "bottomLeft"].flatMap((name) => ["x", "y"].map((axis) => [`${name}.${axis}`, length(radius)])));
    return {
      gives: [
        ...(near("textColor") === undefined ? [like(rule.gives.color, textColor())] : []),
        ...(near("padding") === undefined ? [like(rule.gives.padding, { left: length(padding), right: length(padding) })] : []),
        ...(near("shape") === undefined ? [like(rule.gives.shape, { type: { value: "RoundedRectangleBorder" }, ...corners })] : []),
      ],
    };
  },

  /** The room of a row of buttons: padding above and below them, or a least height. */
  barRoom({ rule, read, near, like }) {
    const { left, right, start, end } = plainFields(near("buttonPadding")) ?? {};
    const sides = near("buttonPadding") === undefined ? [2 * BAR_UNIT, 2 * BAR_UNIT] : [left ?? start ?? 0, right ?? end ?? 0];
    const unit = (numberOf(sides[0], "buttonPadding") + numberOf(sides[1], "buttonPadding")) / 4;
    const ends = { left: length(unit), right: length(unit) };
    if (lastName(read.at(-1).value) === "padded") return { gives: [like(rule.gives.padding, { ...ends, top: length(2 * unit), bottom: length(2 * unit) })] };
    return { gives: [like(rule.gives.padding, ends), like(rule.gives.limits, { minHeight: length(rule.least) }), like("model", undefined, { model: { property: "alignItems", value: { kind: "keyword", value: "center" } } })] };
  },

  /** A drop-down button whose menu lines up with it keeps the padding of the menu's entries. */
  menuAligned: ({ rule, read, like }) => (read.at(-1).value === true ? { gives: [like(rule.gives, Object.fromEntries(Object.entries(rule.room).map(([side, value]) => [side, length(value)])), { on: rule.on })] } : {}),

  /** The three shadows that Material Design 2 has for some heights. */
  heightShadow({ rule, read, like }) {
    const height = read.at(-1).value;
    const shadows = rule.shadows[height];
    if (!shadows) throw new Missing(`kElevationToShadow has no shadows for the height ${height}`);
    const value = shadows.map(([down, blur, spread, alpha]) => `0px ${down}px ${blur}px ${spread}px #000000${alpha}`).join(", ") || "none";
    return { gives: [like("model", undefined, { on: rule.on, model: { property: "boxShadow", value: { kind: "keyword", value } } })] };
  },

  /** The check of a chip that no theme of the chip colors. */
  chipCheck({ rule, read, near, like }) {
    if (near("checkmarkColor") !== undefined) return {};
    const isDark = lastName(read.at(-1).value) === "dark";
    const onPicture = near("avatar") !== undefined;
    const color = isDark === onPicture ? BLACK : WHITE;
    return { gives: [like(rule.gives, onPicture ? color : [...color.slice(0, 3), CHECK_ALPHA], { on: "checkmark" })] };
  },

  /** A line in the color of the bar under it would not show: it becomes white. */
  lineColor({ rule, read, near, take, around, like }) {
    const own = near("indicatorColor");
    if (read.at(-1).value !== true || own === undefined) return {};
    const back = colorOf(around(rule.back, "the color of the Material under the tabs"), rule.back);
    if (colorOf(own, "indicatorColor").some((part, at) => part !== back[at])) return {};
    take("indicatorColor");
    return { gives: [like(rule.gives, WHITE, { on: "indicator" })] };
  },

  /** A dark surface of Material Design 2 is lighter the higher it lies. */
  raisedSurface({ rule, read, near, take, around, like }) {
    if (read.at(-1).value !== true || around(rule.newer, "whether the app uses Material 3") !== false) return {};
    const height = numberOf(near("elevation") ?? 0, "elevation");
    if (height <= 0 || lastName(around(`${rule.colors}.brightness`, "whether the theme is light or dark")) !== "dark") return {};
    const surface = colorOf(around(`${rule.colors}.surface`, "the surface color of the theme"), "surface");
    const own = colorOf(near("color") ?? surface, "color");
    if (own.slice(0, 3).some((part, at) => part !== surface[at])) return {};
    const over = colorOf(around(`${rule.colors}.onSurface`, "the color of text on the surface"), "onSurface");
    const share = (4.5 * Math.log(height + 1) + 2) / 100;
    take("color");
    return { gives: [like(rule.gives, [...own.slice(0, 3).map((part, at) => Math.round(part + (over[at] - part) * share)), own[3]])] };
  },

  /** An app bar in the look it has while content lies under it. */
  raisedBar({ rule, read, near, facts, around, like }) {
    if (read.at(-1).value !== true) return {};
    const isRest = ({ path, state }) => path === rule.elevation && !state;
    return {
      gives: [
        like(rule.gives.elevation, numberOf(near("scrolledUnderElevation") ?? facts.findLast(isRest)?.value ?? SCROLLED_ELEVATION, "elevation"), { unit: "dp" }),
        ...(near("backgroundColor") === undefined ? [like(rule.gives.color, around(rule.color, "the color of a bar over content"))] : []),
      ],
      change: (fact) => (isRest(fact) ? { ...fact, dropped: true } : fact),
    };
  },

  /** A child that may be larger than the view that pans over it. */
  freeChild: ({ read, like }) => ({
    gives: read.at(-1).value === false ? ["width", "height"].map((property) => like("model", undefined, { on: "child", model: { property, value: { kind: "keyword", value: "max-content" } } })) : [],
  }),
};
