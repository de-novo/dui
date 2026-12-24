// What a container says about one of the widgets in it, such as
// `setOverrideTraitCollection(_:forChild:)`.
import { isDeepStrictEqual } from "node:util";

/** The arguments of the container with those of the child changed as the rule `gives` them, or
 * nothing when the container has no such child. */
export function childChanged(given, { child, among, gives }, call) {
  const list = among.find((name) => Array.isArray(given[name]) && given[name].some((item) => isDeepStrictEqual(item, call[child])));
  if (!list) return;
  const names = Object.keys(gives).filter((name) => Object.hasOwn(call, name));
  const added = Object.fromEntries(names.map((name) => [gives[name], call[name]]));
  const changed = given[list].map((item) => (isDeepStrictEqual(item, call[child]) ? { ...item, arguments: { ...item.arguments, ...added } } : item));
  return { [list]: changed };
}
