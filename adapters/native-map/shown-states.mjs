// Which of its states a button shows. AppKit says it in two sets of masks: what a button changes
// under the pointer (`highlightsBy`) and what it changes while it is on (`showsStateBy`). Measured
// on macOS 26: the other title and the other picture show when exactly one of the two sets has
// the contents in it, and a state that changes neither bezel nor contents is not to be seen.
const BITS = { noCellMask: 0, contentsCellMask: 1, pushInCellMask: 2, changeGrayCellMask: 4, changeBackgroundCellMask: 8 };
const CONTENTS = BITS.contentsCellMask;
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The bits of a set of masks, written by names or as its number. */
export function maskBits(masks) {
  if (Number.isInteger(masks)) return masks >= 0 && masks < 16 ? masks : undefined;
  const bits = [masks].flat().map((name) => BITS[lastName(name)]);
  return bits.includes(undefined) ? undefined : bits.reduce((all, bit) => all | bit, 0);
}

/** The arguments of a widget without the states it does not show, and without what stands in
 * place of its title or picture in a state that it is not in. `rule` is `$shows` of its class. */
export function shownStates(rule, given) {
  if (!rule || (rule.unless && Object.entries(rule.unless).some(([name, words]) => words.includes(lastName(given[name]))))) return given;
  const type = lastName(given[rule.by]) ?? Object.entries(rule.made ?? {}).find(([name]) => given[name] !== undefined)?.[1] ?? rule.usual;
  const usual = rule.masks[type];
  const hidden = new Set();
  let swapped = false;
  rule.states.forEach(({ says, masks, seen }, index) => {
    const bits = given[masks] === undefined ? usual?.[index] : maskBits(given[masks]);
    const saying = Object.entries(says).filter(([name, word]) => lastName(given[name]) === word);
    if (bits === undefined || !saying.length) return;
    if (bits & CONTENTS) swapped = !swapped;
    // The sign of a checkbox is its picture, so a change of the contents shows its state.
    if (!(bits & (seen | (rule.signs.includes(type) ? CONTENTS : 0)))) for (const [name] of saying) hidden.add(name);
  });
  if (!swapped) for (const name of rule.other) hidden.add(name);
  return Object.fromEntries(Object.entries(given).filter(([name]) => !hidden.has(name)));
}

export const maskActions = {
  // A set of masks says nothing by itself: `shownStates` has read it.
  cellMasks(found, value) {
    if (maskBits(value) === undefined) return false;
  },
};
