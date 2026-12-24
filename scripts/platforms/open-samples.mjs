// Sample values for the kinds of `adapters/native-map/open-property-kinds.mjs`.
import { OPEN_ANDROID_INPUTS, OPEN_ANDROID_SAMPLES } from "./open-android-samples.mjs";

const dp = (value) => ({ value, unit: "dp" });
const plain = (value) => ({ value });
const ink = [0, 1, 254, 255];
const named = (platform, path, value) => ({ platform, path, value });
const identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const outline = { fillType: "nonZero", data: "M0 0H12L6 8Z" };
const effect = (type, part, color) => ({
  color: plain(ink),
  amount: { value: 0.5, with: [named("macOS", `SwiftUICore.${type}.color`, color)] },
  bias: { value: 0.2, with: [named("macOS", `SwiftUICore.${type}.color`, color)] },
})[part];

const SUPERVIEW = { width: dp(100), height: dp(80) };
const PINNED = { firstItem: "self", firstAttribute: "top", relation: "equal", secondItem: "superview", secondAttribute: "top", constant: dp(6) };
const CONSTRAINT_LISTS = {
  list: plain([PINNED]),
  near: plain({ trackingConstraints: [PINNED], edge: "bottom" }),
  away: plain({ trackingConstraints: [PINNED], edge: "top" }),
  format: plain({ format: "V:|-6-[title(20)]", opts: [], metrics: {}, views: { title: "self" } }),
};

/** Sample facts by value kind, given the entry or the write that names the kind. */
export const OPEN_SAMPLES = {
  ...OPEN_ANDROID_SAMPLES,
  markPositions: ({ fields }) =>
    fields ? { ticks: plain([20, 50]), "in.lowerBound": plain(0), "in.upperBound": plain(100) } : plain([0.25, 0.5]),
  multiplyFilter: () => plain(ink),
  byteMatrix: () => plain([1, 0, 0, 0, 51, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]),
  luminanceFilter: () => plain(true),
  matrixFields: () => plain({ r1: 0.5, g2: 0.5, b5: 0.25 }),
  layerPerspective: () => plain(identity.map((cell, at) => (at === 11 ? -0.002 : cell))),
  layerEdges: ({ part }) =>
    part === "allows" ? plain(true) : { value: ["layerLeftEdge", "layerBottomEdge"], with: [named("iOS", "QuartzCore.CALayer.allowsEdgeAntialiasing", true)] },
  styleShadow: () => ({ type: plain("drop"), radius: dp(4), y: dp(2) }),
  hundredths: () => plain(60),
  gridColor: () => plain([ink]),
  backdropBlur: () => plain([{ name: "CIGaussianBlur", inputRadius: 8 }]),
  mergedOutline: () => plain([outline]),
  listMarker: () => plain([{ markerFormat: "{decimal}.", listOptions: [] }]),
  surfaceLights: () =>
    plain([{ type: "distant", color: ink, intensity: 0.5, directionX: 0, directionY: -1, directionZ: 1 }]),
  surfaceReflection: () => plain({ diffuse: { color: ink }, specular: { color: ink, shininess: 20 } }),
  lightBlend: () => plain("Plus"),
  monochrome: ({ part }) => effect("_ColorMonochromeEffect", part, ink),
  threshold: ({ part }) => effect("_AlphaThresholdEffect", part, ink),
  invisibleMarks: () => plain(true),
  quarterTurns: () => plain(3),
  strokeAlign: () => plain(-1),
  offsetPart: () => plain({ dx: 3, dy: -4 }),
  scrollbarMargins: ({ part }) => ({
    ...(part === "padding" ? plain({ top: 1, bottom: 2 }) : dp(3)),
    direction: "ltr",
    with: [named("Flutter", "widgets.RawScrollbar.scrollbarOrientation", "right")],
  }),
  siblingEdges: () => plain({ id: "title", margins: { left: 0, right: 0, start: 0, end: 0, top: 0, bottom: 0 } }),
  autoresizing: ({ input }) => {
    const [platform, view, part] = input.startsWith("iOS") ? ["iOS", "UIKit.UIView", "flexibleWidth"] : ["macOS", "AppKit.NSView", "width"];
    return { value: [part], container: SUPERVIEW, with: [named(platform, `${view}.frame`, { x: dp(4), y: dp(6), width: dp(40), height: dp(20) })] };
  },
  layerConstraints: () => ({ value: [{ attribute: "minX", sourceName: "superlayer", sourceAttribute: "minX", offset: dp(5) }], container: SUPERVIEW }),
  viewConstraints: ({ part, spacing }) =>
    CONSTRAINT_LISTS[part] ??
    plain(
      part === "relation"
        ? { view1: "self", attr1: "trailing", relation: "equal", view2: "superview", attr2: "trailing", multiplier: 1, c: -8 }
        : { self: "leadingAnchor", anchor: { item: "superview", attribute: "leadingAnchor" }, ...(spacing ? { multiplier: 1 } : {}) },
    ),
  indicatorInsets: () => ({ ...plain({ top: dp(4), left: dp(6), bottom: dp(8), right: dp(6) }), direction: "ltr" }),
};

/** The sample facts of an entry whose first value has one of these kinds. */
export function openFacts(entry) {
  if (Object.hasOwn(OPEN_ANDROID_INPUTS, entry.input)) return structuredClone(OPEN_ANDROID_INPUTS[entry.input]);
  const write = entry.kind ? entry : entry.writes?.[0];
  if (!Object.hasOwn(OPEN_SAMPLES, write?.kind ?? "")) return;
  const sample = OPEN_SAMPLES[write.kind](write);
  if (write.fields) return [plain(sample)];
  return [write.field ? plain({ [write.field]: sample }) : sample];
}
