// How much of the screen a sheet covers when it opens: at the detent that the app chose, or at the
// smallest of those it allows. A rule `detents` names the arguments with the
// choice and with the page that stays bright, and the share of the screen of each detent that the
// platform names.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNumber = (value) => typeof value === "number" && Number.isFinite(value);

/** The name of a detent or of its identifier: `medium` for `PresentationDetent.medium` and for
 * `Detent.medium()`, `height` for `height(_:)`. */
function nameOf(value) {
  const written = typeof value === "string" ? value : value?.type;
  return written?.replace(/\(.*$/, "").split(".").at(-1);
}

/** A detent as `{ fraction }` of the room for a sheet or as a `{ height }`. `undefined` for one that
 * only the app can tell. */
function sizeOf(value, fractions) {
  const [name, amount] = [nameOf(value), value?.arguments?._];
  const fraction = own(fractions, name);
  if (fraction !== undefined) return { fraction };
  return ["fraction", "height"].includes(name) && isNumber(amount) ? { [name]: amount } : undefined;
}

/** Whether one is as large as the other. `undefined` for a height beside a share, which the screen
 * decides, unless the share is all of it. */
function covers(one, other) {
  if (one.fraction === 1) return true;
  if (other.fraction === 1) return false;
  for (const unit of ["fraction", "height"]) if (own(one, unit) !== undefined && own(other, unit) !== undefined) return one[unit] >= other[unit];
}

const smallest = (sizes) => sizes.find((one) => sizes.every((other) => covers(other, one)));

/** Whether the page behind stays bright at this size: always, never, or up to some detent. */
function isBright(said, size, fractions) {
  const name = nameOf(said);
  if (said == null || ["automatic", "disabled"].includes(name)) return false;
  const most = own(said.arguments, "upThrough") ?? (name === "enabled" ? undefined : said);
  if (most === undefined) return true;
  const limit = sizeOf(most, fractions);
  return limit && covers(limit, size);
}

/** The numbers of a sheet with these detents: `fraction` or `height`, none for the largest one, and
 * `undimmed`. `undefined` when they do not say how large it is. */
export function sheetNumbers(detents, { chosen, bright, fractions }) {
  const sizes = [detents].flat().map((value) => sizeOf(value, fractions));
  const picked = chosen == null ? undefined : sizeOf(chosen, fractions);
  if (sizes.length === 0 || sizes.includes(undefined) || (chosen != null && !picked)) return;
  const size = picked ?? smallest(sizes);
  const undimmed = size && isBright(bright, size, fractions);
  if (undimmed === undefined) return;
  return { ...(size.fraction === 1 ? {} : size), ...(undimmed ? { undimmed: 1 } : {}) };
}

export const sheetActions = {
  detents(found, value, { rule, given }) {
    const numbers = sheetNumbers(value, { chosen: given[rule.opens], bright: given[rule.bright], fractions: rule.fractions });
    if (!numbers) return false;
    Object.assign(found.numbers, numbers);
    // SwiftUI shows (`showsSizes`) that a sheet has several sizes, unless the app says otherwise (`shownBy`).
    const isOwn = given.showsSizes === true && ["automatic", undefined].includes(nameOf(given[rule.shownBy] ?? undefined));
    if (isOwn && [value].flat().length > 1) found.numbers.grabber = 1;
  },
};
