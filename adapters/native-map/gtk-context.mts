// Live bindings of the GTK rules. These ports keep the JS Array constructor,
// Map identity and SDK coercion, including RangeError for an invalid length.
import { around, type Rules } from "./appearance.mts";
import { measurement, place } from "./observations.mts";
import { expandBundles, nativeBundles } from "./inputs.mts";
const ports = {
  expandBundles,
  bundle: (name: string) => nativeBundles.get(name),
  serialize: JSON.stringify,
  measurement,
  place,
  number: Number,
  repeated: (count: number, item: object) => Array(count).fill(item),
  map: (entries: [unknown, unknown][]) => new Map(entries),
};
type Tables = Record<"gtkSizeRules" | "gtkPlaceRules" | "gtkDesktopRules", Rules>;
export const {
  gtkSizeRules,
  gtkPlaceRules,
  gtkDesktopRules,
  gtkValues,
}: Tables & { gtkValues: (facts: object[]) => object[] } = around(
  "platforms.tables",
  undefined,
  "gtk",
  ports,
);
