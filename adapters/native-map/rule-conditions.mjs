// When a rule of rules/input/content.v1.json holds: what the other arguments have to be.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";

// A name with or without the type it belongs to: `Open` and `DrawerValue.Open`. `*` is any
// value that is not empty.
const isSame = (value, wanted) => value === wanted || (wanted === "*" && Boolean(value)) || (isText(value) && isText(wanted) && value.endsWith("." + wanted));

/** Whether the other arguments let this one show: `when` one has a value, or one of several
 * such lists holds, `unless` one is there. */
export function holds({ when = {}, unless, default: defaults }, given) {
  const valueOf = (key) => (Object.hasOwn(given, key) ? given[key] : own(defaults, key));
  const allSame = (wanted) => Object.entries(wanted).every(([key, value]) => isSame(valueOf(key), value));
  return [when].flat().some(allSame) && (!unless || valueOf(unless) == null);
}
