// The text of a password: a sign for each letter, which the look draws or the app chooses, and
// the last letter, which some systems leave open for a moment after its key.
//
// Facts: https://developer.android.com/reference/kotlin/androidx/compose/foundation/text/input/TextObfuscationMode,
// https://docs.gtk.org/gtk4/property.Entry.invisible-char.html,
// https://docs.gtk.org/gtk4/property.Settings.gtk-entry-password-hint-timeout.html
import { holds } from "./rule-conditions.mjs";

const isText = (value) => typeof value === "string";

/** A sign as an app names it: a text, or the number of its character. `0` is no sign. */
function signOf(value) {
  if (Number.isInteger(value) && value > 0) return String.fromCodePoint(value);
  return isText(value) && [...value].length === 1 ? value : undefined;
}

/** The text with a sign for each letter, but for the last one while it still shows. */
export function hiddenText(text, sign, showsLast = false) {
  const letters = [...text];
  return letters.map((letter, at) => (showsLast && at === letters.length - 1 ? letter : sign)).join("");
}

export const hiddenTextActions = {
  /** The text of a class without a control, in the clear when the app has it `open`. */
  masked(found, value, { rule, given }) {
    if (isText(value) && rule.open && holds({ when: rule.open }, given)) return void found.children.push(value);
    const sign = given[rule.by] === undefined ? rule.masked : signOf(given[rule.by]);
    if (!isText(value) || !sign) return false;
    found.children.push(found.lastShows ? hiddenText(value, found.lastShows, true) : hiddenText(value, sign));
  },
  /** The sign of the app's own, as the model writes it. */
  sign(found, value) {
    const sign = signOf(value);
    if (!sign || sign === '"') return false;
    found.style.push(["textMask", `"${sign}"`]);
  },
  /** The milliseconds since the last key: the letter shows while they are fewer than `within`. */
  lastShows(found, value, { rule, given }) {
    const within = isText(rule.within) ? (given[rule.within] ?? 0) : rule.within;
    if (![value, within].every(Number.isFinite)) return false;
    if (value < within) found.lastShows = signOf(given[rule.by]) ?? rule.lastShows;
  },
};

/** The text of a control whose last letter shows, written out, and that no look hides again. */
export function withLastLetter(slots, sign) {
  if (!sign || !slots.text?.every(isText)) return slots;
  return { ...slots, text: [hiddenText(slots.text.join(""), sign, true)] };
}
