// An Android window whose frame moves while it is shown, such as a dialog that the input method
// pushes up (source model §9): the window manager slides it from its old place to the new one,
// with the duration and the interpolator of the platform's `window_move_from_decor`, unless the
// theme sets `windowNoMoveAnimation`. A pinned window does not move so. The facts are those of the
// framework's public source: WindowState.handleWindowMovedIfNeeded, canPlayMoveAnimation and
// MoveAnimationSpec, PhoneWindow (the theme flag) and WindowConfiguration.hasMovementAnimations,
// https://android.googlesource.com/platform/frameworks/base/+/main/
import { readFileSync } from "node:fs";
import { gap } from "./motion-table.mjs";

const WINDOWS = JSON.parse(readFileSync(new URL("../../rules/input/android-windows.v1.json", import.meta.url), "utf8"));
const MOVE = "@android:anim/window_move_from_decor";

/** The place of the window's corner on the screen, in dp. */
const placeOf = (value, what) => (Array.isArray(value) && value.length === 2 && value.every(Number.isFinite) ? value : gap("The window's place before and after the change is a fact of the layout", what));

/** The move of the window from where it was `before` to where it is `after`; `effect` converts
 * the translation. */
export function windowMoveMotion(fact, { effect }) {
  if (fact.windowNoMoveAnimation === undefined && fact.theme === undefined) gap("Whether the theme sets windowNoMoveAnimation is a fact of the application");
  if (fact.windowNoMoveAnimation === true || fact.pinned === true) return [];
  const [before, after] = [placeOf(fact.before, "before"), placeOf(fact.after, "after")];
  if (before[0] === after[0] && before[1] === after[1]) return [];
  const { duration, interpolator } = WINDOWS.resources[MOVE].arguments;
  const moved = { fromXDelta: before[0] - after[0], toXDelta: 0, fromYDelta: before[1] - after[1], toYDelta: 0, duration, interpolator };
  return effect({ platform: fact.platform, from: fact.from, motion: "effect", type: "translate", arguments: moved, unit: "dp", trigger: { kind: "change" } });
}
