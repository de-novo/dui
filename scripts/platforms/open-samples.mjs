// Sample values for the kinds of `adapters/native-map/open-property-kinds.mjs`.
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

/** Sample facts by value kind, given the entry or the write that names the kind. */
export const OPEN_SAMPLES = {
  markPositions: ({ fields }) =>
    fields ? { ticks: plain([20, 50]), "in.lowerBound": plain(0), "in.upperBound": plain(100) } : plain([0.25, 0.5]),
  multiplyFilter: () => plain(ink),
  byteMatrix: () => plain([1, 0, 0, 0, 51, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]),
  luminanceFilter: () => plain(true),
  matrixFields: () => plain({ r1: 0.5, g2: 0.5, b5: 0.25 }),
  layerPerspective: () => plain(identity.map((cell, at) => (at === 11 ? -0.002 : cell))),
  smoothedEdges: () => plain(["layerLeftEdge", "layerBottomEdge"]),
  styleShadow: () => ({ type: plain("drop"), radius: dp(4), y: dp(2) }),
  hundredths: () => plain(60),
  gridColor: () => plain([ink]),
  backdropBlur: () => plain([{ name: "CIGaussianBlur", inputRadius: 8 }]),
  mergedOutline: () => plain([outline]),
  blurRamp: () =>
    plain({ type: "linear", start: { x: dp(0), y: dp(0) }, end: { x: dp(0), y: dp(80) }, stops: [{ fraction: 0, radius: dp(0) }, { fraction: 1, radius: dp(12) }] }),
  listMarker: () => plain([{ markerFormat: "{decimal}.", listOptions: [] }]),
  surfaceLights: () =>
    plain([{ type: "distant", color: ink, intensity: 0.5, directionX: 0, directionY: -1, directionZ: 1 }]),
  surfaceReflection: () => plain({ diffuse: { color: ink }, specular: { color: ink, shininess: 20 } }),
  surfaceRelief: () => plain({ shape: "convex", thickness: dp(4), bevelWidth: dp(6) }),
  lightBlend: () => plain("Plus"),
  monochrome: ({ part }) => effect("_ColorMonochromeEffect", part, ink),
  threshold: ({ part }) => effect("_AlphaThresholdEffect", part, ink),
  invisibleMarks: () => plain(true),
  indicatorInsets: () => ({ ...plain({ top: dp(4), left: dp(6), bottom: dp(8), right: dp(6) }), direction: "ltr" }),
};

/** The sample facts of an entry whose first value has one of these kinds. */
export function openFacts(entry) {
  const write = entry.kind ? entry : entry.writes?.[0];
  if (!Object.hasOwn(OPEN_SAMPLES, write?.kind ?? "")) return;
  const sample = OPEN_SAMPLES[write.kind](write);
  if (write.fields) return [plain(sample)];
  return [write.field ? plain({ [write.field]: sample }) : sample];
}
