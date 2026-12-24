// Properties of the model itself, for a rule whose result no input of the platform states. An
// input of another platform is no stand-in: what it writes can change with that platform.
import { hex } from "./native-shapes.mjs";
import { sixDecimals } from "./rounding.mjs";

/** One property for the element, or for the part `on` of it. */
export const modelFact = (like, property, value, on) => like("model", undefined, { ...(on ? { on } : {}), model: { property, value } });

export const plainNumber = (value) => ({ kind: "number", value: sixDecimals(value) });
export const colorValue = (rgba) => ({ kind: "color", value: hex(rgba) });
export const lengthValue = (value, unit) => ({ kind: "length", value: sixDecimals(value), unit });

/** What lies inside the box by these distances, one for each side. */
export const insetClip = (inset, unit) => ({
  kind: "clipShape",
  clips: [{ shape: { inset: Object.fromEntries(["top", "right", "bottom", "left"].map((side) => [side, { value: inset[side], unit }])) } }],
});
