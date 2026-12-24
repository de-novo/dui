// The band that code of a Flutter app puts over the chosen row of each wheel of a Cupertino picker,
// in the place of the one band over all of them. `selectionOverlayBuilder` runs once for each
// column, so its result is a view, or null, for each column in the order in which they stand.

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The wheels of a picker as they stand, by the numbers that its order gave. */
function wheelsInOrder(slots, numbers = {}) {
  const place = (name, usual) => own(numbers, name) ?? usual;
  const time = own(numbers, "period-first") ? ["period", "hour", "minute"] : ["hour", "minute", "second", "period"];
  const days = ["month", "day", "year"].map((name, at) => [name, place(`${name}-at`, at)]).sort(([, a], [, b]) => a - b);
  const clock = own(numbers, "date-last") ? [...time, "date"] : ["date", ...time];
  return [...days.map(([name]) => name), ...clock].filter((name) => slots[name]?.length);
}

export const wheelBandActions = {
  wheelBands(found, bands) {
    // Without a builder the picker has its usual band.
    if (bands === null) return;
    if (!Array.isArray(bands)) return false;
    found.bands = bands;
  },
};

/** The picker with a band on each of its wheels, or `undefined` when there are not as many. */
export function withWheelBands(control, slots, bands) {
  if (!bands) return { control, slots };
  const wheels = wheelsInOrder(slots, control.numbers);
  if (wheels.length !== bands.length) return;
  const placed = wheels.flatMap((name, at) => (bands[at] === null ? [] : [[`${name}-selection`, [bands[at]]]]));
  return { control: { ...control, numbers: { ...control.numbers, banded: 1 } }, slots: { ...slots, ...Object.fromEntries(placed) } };
}
