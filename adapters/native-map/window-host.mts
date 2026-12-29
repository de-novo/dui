// Node supplies the app's live controls, motion errors, callbacks and JS
// spread semantics. The projection keeps shared nodes out of JSON plans.
import { isDeepStrictEqual } from "node:util";
import { checkedProject } from "./rust.mts";
import { motion, MotionGap } from "./motion-facts.mts";
import { Missing } from "./missing-fact.mts";
import { overlay } from "./tree.mts";
const ports = {
  detentName: (written?: string) => written?.replace(/\(.*$/, "").split(".").at(-1),
  cycle: () => {
    throw new RangeError("Maximum call stack size exceeded");
  },
  overlay,
  motion,
  equal: isDeepStrictEqual,
  filling: [
    ["width", "100%"],
    ["height", "100%"],
  ],
  omit: (input: object, keys: PropertyKey[]) => {
    const out: Record<PropertyKey, unknown> = { ...input };
    for (const key of keys) delete out[key];
    return out;
  },
  declarations: (original: unknown[] | undefined, size: unknown[]) => [
    ...(original ?? []),
    ...size,
  ],
};
function project(name: string, found: object, value: unknown, context: object) {
  return checkedProject("window_content", name, found, value, context, ports);
}
function action(name: string) {
  return (found: object, value: unknown, context: object) => project(name, found, value, context);
}
function scroll(name: string) {
  return (found: object, value: unknown, context: object) => {
    try {
      return project(name, found, value, context);
    } catch (error) {
      if (error instanceof MotionGap) throw new Missing(error.message);
      throw error;
    }
  };
}
export const windowTabs = action("windowTabs");
export const hosted = action("hosted");
export const decorations = action("decorations");
export const card = action("card");
export const sharePreview = action("sharePreview");
export const sheetActions = { detents: action("detents") };
export const movedContentActions = { swipedAside: action("swipedAside"), pulled: action("pulled") };
export const scrollViewActions = {
  indicators: scroll("indicators"),
  scrollers: scroll("scrollers"),
};
export const sheetNumbers = (value: unknown, options: object) =>
  project("sheetNumbers", {}, value, options);
export const scrolled = (value: object, rule: object) => project("scrolled", {}, value, rule);
export const framed = (value: object, rule: object) => project("framed", {}, value, rule);
