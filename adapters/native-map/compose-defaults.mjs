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

import { selection } from "./android-selection.mjs";

const select = (kind, value) => selection({ default: kind }, value);
const channels = (value) => Array.isArray(value) ? value.map(Number) : undefined;

export const composeDefaultRules = {
  /** The room at the ends of an input chip: less beside an avatar or the text. */
  chipPadding({ rule, read, like }) {
    const { hasAvatar = false, hasLeadingIcon = false, hasTrailingIcon = false } = read.at(-1).value ?? {};
    return { gives: [like(rule.gives, select("chip", { avatar: !!hasAvatar, leading: !!hasLeadingIcon, trailing: !!hasTrailingIcon }))] };
  },

  /** A search bar between two widths, or one that follows the room beside the buttons. */
  searchBarWidth({ rule, read, around, like }) {
    const { path, value } = read.at(-1);
    if (path.endsWith(".Bounded")) return { gives: [like(rule.gives.within, select("bounded", {}))] };
    const room = numberOf(around(rule.room, "the room between the buttons of the bar"), rule.room);
    const most = value?.maxWidth === undefined ? undefined : numberOf(value.maxWidth, "maxWidth");
    return { gives: [like(rule.gives.width, select("search", { room, most }), { unit: "dp" })] };
  },

  /** The least room of something to touch, unless the app switches that off around it. */
  touchSize({ rule, given, around, like }) {
    if (given("LocalMinimumInteractiveComponentEnforcement") === false) return {};
    if (given("minimumInteractiveComponentSize") !== true) return {};
    let size;
    try {
      size = numberOf(around(rule.gives, "the least size to touch"), rule.gives);
    } catch (error) {
      // The default of the library.
      if (!(error instanceof Missing)) throw error;
    }
    return { gives: [like(rule.gives, select("touch", { size }), { unit: "dp" })] };
  },

  /** The line under a filled text field, inside its lower edge. */
  indicatorLine({ rule, read, around, like }) {
    const value = read.at(-1).value ?? {};
    const { enabled = true, isError, textFieldShape } = value;
    const field = { enabled: !!enabled, invalid: !!isError, shaped: !!textFieldShape };
    let plan = select("role", field);
    if (plan.askFocus) plan = select("role", { ...field, focused: around(rule.focus, "whether the field has the focus") === true });
    const { role, key, thickness } = plan;
    const color = around(`${rule.colors}.${role}`, `the ${role} color of the theme`);
    const width = numberOf(value[key] ?? thickness, "the thickness of the line");
    const line = select("indicator", { role, color: channels(color), enabled: !!enabled, width });
    return { gives: line ? [like("model", undefined, { model: { property: "boxShadow", value: line } })] : [] };
  },

  /** The layer in the color of the content over something with the focus. */
  focusLayer({ rule, around, like }) {
    if (around(rule.focus, "whether the element has the focus") !== true) return {};
    const color = channels(around(rule.content, "the color of the content"));
    const value = select("focus", { color, role: rule.content });
    return { gives: [like("model", undefined, { on: "stateLayer", model: { property: "background", value } })] };
  },
};
