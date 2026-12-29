// Preserve live SDK callbacks, source objects and Missing exceptions. The
// JS iterator and method ports also preserve native malformed-input errors.
import { checkedProject } from "./rust.mts";
import { Missing } from "./missing-fact.mts";
import { selection, androidValue } from "./android-host.mts";
import { display, measurement, placed } from "./observations.mts";
import { numberOf } from "./scroll-facts.mts";
const ports = {
  selection,
  androidValue,
  serialize: JSON.stringify,
  missing: (message: string) => {
    throw new Missing(message);
  },
  repeated: (count: number, item: object) => Array(count).fill(item),
  cycle: () => {
    throw new RangeError("Maximum call stack size exceeded");
  },
  member: (name: string, args: object) => name in args,
  replace: (pattern: string, key: string) => pattern.replace("*", key),
  display,
  measurement,
  placed,
  numberOf,
  number: Number,
  channels: (value: Iterable<unknown>) => {
    const observed = () => ({ value });
    const [r, g, b] = observed().value;
    return [r, g, b];
  },
  invalidStates: (states: unknown[]) => states.flatMap((value) => value),
};

function operation(name: string) {
  return (context: object) => {
    const result = checkedProject("android_context", name, context, ports, null);
    if (result.error) throw new Missing(result.error);
    if (!("theme" in result) && !result.drop) return result;
    const change = (fact: object) => checkedProject("android_change", result, fact, ports, null);
    return result.drop ? { gives: result.gives, change } : { change };
  };
}
export const androidPartRules = {
  themed: operation("themed"),
  ratioOfPicture: operation("ratioOfPicture"),
  clippedByLevel: operation("clippedByLevel"),
  scaledByLevel: operation("scaledByLevel"),
  statePadding: operation("statePadding"),
  opticalBounds: operation("opticalBounds"),
  iconSpace: operation("iconSpace"),
  stateAnimator: operation("stateAnimator"),
  outline: operation("outline"),
  clippedChildren: operation("clippedChildren"),
  otherAnchor: operation("otherAnchor"),
  barParts: operation("barParts"),
  selectorOrder: operation("selectorOrder"),
  fadingBars: operation("fadingBars"),
  fastScroll: operation("fastScroll"),
  fastScrollText: operation("fastScrollText"),
  fastScrollTrack: operation("fastScrollTrack"),
  plainRows: operation("plainRows"),
  foundLinks: operation("foundLinks"),
  fontFile: operation("fontFile"),
  cursorBox: operation("cursorBox"),
  languageLine: operation("languageLine"),
};
export const androidWindowRules = {
  barBackground: operation("barBackground"),
  barDivider: operation("barDivider"),
  leastWidth: operation("leastWidth"),
  floating: operation("floating"),
  behindWindow: operation("behindWindow"),
  windowInDisplay: operation("windowInDisplay"),
  freeWindow: operation("freeWindow"),
  launcherCells: operation("launcherCells"),
  cutout: operation("cutout"),
  betweenBars: operation("betweenBars"),
  splitBar: operation("splitBar"),
  rightToLeft: operation("rightToLeft"),
};

// Compose results can themselves be live app objects, including cyclic values.
function choice(name: string) {
  return (context: object) => checkedProject("compose_choice", name, context, ports, null);
}
export const composeChoices = {
  insets: choice("insets"),
  greatestInsets: choice("greatestInsets"),
  hairline: choice("hairline"),
  tonalSurface: choice("tonalSurface"),
  wallpaper: choice("wallpaper"),
  cells: choice("cells"),
  shiftOfAscent: choice("shiftOfAscent"),
  family: choice("family"),
  outlineResult: choice("outlineResult"),
  callbackResult: choice("callbackResult"),
};
