// Sizes and places of SwiftUI views that follow from what stands around them: the size that the
// parent offers (`GeometryProxy.size`) or the container that scrolls (`ScrollGeometry.containerSize`).
// Each rule gives the plain `frame` or `padding` with which SwiftUI draws the same picture
// (measured with NSHostingView, macOS 26.5; the names of the inputs are in
// rules/input/native-surroundings.v1.json).
import { Missing } from "./missing-fact.mjs";
import { view } from "./appearance.mjs";

export const appleSizeRules = {
  ratioFrame: view("ratioFrame", 0),
  containerFrame: view("containerFrame", 0),
  unsizedCell: view("unsizedCell", 0),
  centeredAt: view("centeredAt", 0),
  guidePadding: view("guidePadding", 0),
  buttonWidth: view("buttonWidth", 0),
  askedSize: view("askedSize", 0),

  /** What the app's code made of the geometry of a view, as the effects it returned. */
  returnedEffects({ rule, read: [fact], like }) {
    const arg = fact.value?.result;
    const result = arg && typeof arg === "object" && "value" in arg ? arg.value : arg;
    if (!Array.isArray(result)) throw new Missing(`${fact.path} is code of the app, and its result is not given`);
    return { gives: result.map(({ name, value }) => like(`${rule.type}.${name}`, value)) };
  },
};
