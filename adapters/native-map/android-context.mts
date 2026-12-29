// Live bindings of the Android rules and Compose choices. These ports keep the
// JS operators and iterators, with their errors for malformed SDK values.
import { around, type Rules } from "./appearance.mts";
import { selection, androidValue } from "./android-host.mts";
import { display, measurement, placed } from "./observations.mts";
const ports = {
  selection,
  androidValue,
  serialize: JSON.stringify,
  repeated: (count: number, item: object) => Array(count).fill(item),
  member: (name: string, args: object) => name in args,
  replace: (pattern: string, key: string) => pattern.replace("*", key),
  display,
  measurement,
  placed,
  number: Number,
  channels: (value: Iterable<unknown>) => {
    const observed = () => ({ value });
    const [r, g, b] = observed().value;
    return [r, g, b];
  },
};
export const { androidPartRules, androidWindowRules, composeChoices }: Record<string, Rules> =
  around("platforms.tables", undefined, "android", ports);
