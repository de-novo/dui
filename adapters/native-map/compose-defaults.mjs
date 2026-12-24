// Modifiers and defaults of Compose Material that calculate a size or a color: the room of a
// chip, the width of a search bar, the least size to touch, the line under a text field, and
// the layer over something that has the focus.
//
// Facts: the androidx sources of Compose Material 3 (Apache-2.0),
// https://github.com/androidx/androidx/tree/androidx-main/compose/material3/material3/src
// (Chip.kt, SearchBar.kt, InteractiveComponentSize.kt, TextFieldDefaults.kt, Ripple.kt and
// tokens/FilledTextFieldTokens.kt, tokens/StateTokens.kt).
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const length = (value) => ({ value, unit: "dp" });
const TOUCH = 48;
const SEARCH = { least: 360, most: 720, narrow: 312, share: 0.5 };
const FOCUS_OPACITY = 0.1;
const DISABLED_OPACITY = 0.38;

/** The color with a share of its opacity, as red, green, blue and alpha up to 255. */
function faded(color, share, what) {
  if (!Array.isArray(color) || color.length !== 4) throw new Missing(`${what} is not a color`);
  return [...color.slice(0, 3), color[3] * share];
}
const hex = (color) => `#${color.map((part) => Math.round(part).toString(16).padStart(2, "0")).join("")}`;

export const composeDefaultRules = {
  /** The room at the ends of an input chip: less beside an avatar or the text. */
  chipPadding({ rule, read, like }) {
    const { hasAvatar = false, hasLeadingIcon = false, hasTrailingIcon = false } = read.at(-1).value ?? {};
    return { gives: [like(rule.gives, { start: length(hasAvatar || !hasLeadingIcon ? 4 : 8), end: length(hasTrailingIcon ? 8 : 4) })] };
  },

  /** A search bar between two widths, or one that follows the room beside the buttons. */
  searchBarWidth({ rule, read, around, like }) {
    const { path, value } = read.at(-1);
    if (path.endsWith(".Bounded")) return { gives: [like(rule.gives.within, { min: length(SEARCH.least), max: length(SEARCH.most) })] };
    const room = numberOf(around(rule.room, "the room between the buttons of the bar"), rule.room);
    const width = room <= SEARCH.narrow ? room : Math.max(SEARCH.narrow, room * SEARCH.share);
    const most = value?.maxWidth === undefined ? Infinity : numberOf(value.maxWidth, "maxWidth");
    return { gives: [like(rule.gives.width, Math.min(width, most), { unit: "dp" })] };
  },

  /** The least room of something to touch, unless the app switches that off around it. */
  touchSize({ rule, given, around, like }) {
    if (given("LocalMinimumInteractiveComponentEnforcement") === false) return {};
    if (given("minimumInteractiveComponentSize") !== true) return {};
    let size = TOUCH;
    try {
      size = numberOf(around(rule.gives, "the least size to touch"), rule.gives);
    } catch (error) {
      // The default of the library.
      if (!(error instanceof Missing)) throw error;
    }
    return { gives: [like(rule.gives, Math.max(size, 0), { unit: "dp" })] };
  },

  /** The line under a filled text field, inside its lower edge. */
  indicatorLine({ rule, read, around, like }) {
    const { enabled = true, isError = false, textFieldShape, focused, unfocused } = read.at(-1).value ?? {};
    if (textFieldShape) throw new Missing("The line follows the shape of the field, which no value of the model describes");
    const isFocused = enabled && around(rule.focus, "whether the field has the focus") === true;
    const role = !enabled ? "onSurface" : isError ? "error" : isFocused ? "primary" : "onSurfaceVariant";
    const color = around(`${rule.colors}.${role}`, `the ${role} color of the theme`);
    const thick = numberOf((isFocused ? focused : unfocused) ?? (isFocused ? 2 : 1), "the thickness of the line");
    const line = `inset 0px ${-thick}px 0px 0px ${hex(faded(color, enabled ? 1 : DISABLED_OPACITY, role))}`;
    return { gives: thick > 0 ? [like("model", undefined, { model: { property: "boxShadow", value: { kind: "keyword", value: line } } })] : [] };
  },

  /** The layer in the color of the content over something with the focus. */
  focusLayer({ rule, around, like }) {
    if (around(rule.focus, "whether the element has the focus") !== true) return {};
    const color = faded(around(rule.content, "the color of the content"), FOCUS_OPACITY, rule.content);
    return { gives: [like("model", undefined, { on: "stateLayer", model: { property: "background", value: { kind: "color", value: hex(color) } } })] };
  },
};
