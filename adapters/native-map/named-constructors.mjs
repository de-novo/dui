// Constructors with a name of their own, such as `FilledButton.tonal`: `constructors` of
// rules/controls/bindings.v1.json. Each one makes its class, with what it says about it.
import { readFileSync } from "node:fs";

const { platforms } = JSON.parse(readFileSync(new URL("../../rules/controls/bindings.v1.json", import.meta.url), "utf8"));
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The class that a named constructor makes as `type`, and what it says about its control.
 * `undefined` for any other name. */
export function constructed(platform, type) {
  const said = own(own(platforms, platform)?.constructors, type);
  return said && { type: type.slice(0, type.lastIndexOf(".")), said };
}
