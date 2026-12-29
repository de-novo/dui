// Sample values for the value kinds of UIKit, AppKit, SwiftUI and Core Animation inputs.
// A value that only the SDK's own makers build is written as the call that makes it, the
// form a fact has in source with the parameter names of the declaration, so the sample also passes through the native value table.
const color = [0, 1, 254, 255];
const dp = (value) => ({ value, unit: "dp" });
const api = (name, args) => ({ value: { api: name, ...(args ? { args } : {}) } });

const colors = { value: [color, [0, 0, 255, 255]] };
const center = api("SwiftUICore.UnitPoint.center");
const degrees = (value) => api("SwiftUICore.Angle.degrees(_:)", { degrees: { value } });
const isUIKit = (field) => field.startsWith("configuration.");
const insetCapsule = api("SwiftUICore.Capsule.inset(by:)", { self: api("SwiftUICore.Shape.capsule"), amount: dp(5) });
// Structures by the last part of the argument name that a write reads.
const TYPED = {
  box: (field) =>
    isUIKit(field)
      ? api("UIKit.UICornerConfiguration.corners(radius:)", {
          radius: api("UIKit.UICornerRadius.fixed(_:)", { radius: dp(6) }),
        })
      : api("SwiftUICore.RoundedRectangle.init(cornerRadius:style:)", { cornerRadius: dp(6) }),
  inscribed: () => api("SwiftUICore.Circle.init()"),
  outline: () => insetCapsule,
  concentricShape: (field) =>
    isUIKit(field)
      ? api("UIKit.UICornerConfiguration.corners(radius:)", {
          radius: api("UIKit.UICornerRadius.containerConcentric(minimum:)", { minimum: dp(4) }),
        })
      : api("SwiftUICore.ConcentricRectangle.init(corners:isUniform:)", {
          corners: api("SwiftUICore.Edge.Corner.Style.concentric(minimum:)", { minimum: dp(4) }),
        }),
  radialGradient: () =>
    api("SwiftUICore.RadialGradient.init(colors:center:startRadius:endRadius:)", {
      colors,
      center,
      startRadius: dp(0),
      endRadius: dp(20),
    }),
  ellipticalGradient: () =>
    api(
      "SwiftUICore.EllipticalGradient.init(colors:center:startRadiusFraction:endRadiusFraction:)",
      { colors, center },
    ),
  meshGradient: () =>
    api(
      "SwiftUICore.MeshGradient.init(width:height:points:colors:background:smoothsColors:colorSpace:)",
      {
        width: { value: 2 },
        height: { value: 2 },
        points: { value: [[0, 0], [1, 0], [0, 1], [1, 1]] },
        colors: { value: [color, [0, 0, 255, 255], [0, 0, 255, 255], color] },
      },
    ),
  angularGradient: () =>
    api("SwiftUICore.AngularGradient.init(colors:center:angle:)", {
      colors,
      center,
      angle: degrees(90),
    }),
  imagePaint: () =>
    api("SwiftUICore.ImagePaint.init(image:sourceRect:scale:)", {
      image: { value: { path: "images/tile.png", width: 24, height: 16, scale: 2 } },
      sourceRect: { value: { x: 0.25, y: 0, width: 0.5, height: 1 } },
      scale: { value: 1 },
    }),
};

/** The argument that supplies a structure to a write, as `[name, value]`. */
export function structureFor(write) {
  const split = write.field?.lastIndexOf(".") ?? -1;
  const type = write.field?.slice(split + 1);
  if (split > 0 && Object.hasOwn(TYPED, type))
    return [write.field.slice(0, split), TYPED[type](write.field)];
}

const item = (size) => ({
  api: "SwiftUI.GridItem.init(_:spacing:alignment:)",
  args: { size, spacing: dp(8) },
});
const KINDS = {
  applePathRect: { value: { x: 3, y: 4, width: 40, height: 32 } },
  cgPathElements: {
    value: { segments: [{ op: "moveTo", x: 3, y: 4 }, { op: "lineTo", x: 43, y: 4 }] },
  },
  // A paint by itself, such as the picture that fills a color of UIKit.
  gradientFill: TYPED.imagePaint(),
  matrixTransform: { value: [2, 0, 0, 2, 5, 6] },
  // A move by (20, 0) and half the size from one copy to the next.
  popoverRoom: { value: false },
  replicatorStep: { value: [0.5, 0, 0, 0, 0, 0.5, 0, 0, 0, 0, 1, 0, 20, 0, 0, 1] },
  // The middle half of the image.
  unitRect: { value: { x: 0.25, y: 0.25, width: 0.5, height: 0.5 } },
  turn: { value: 45 },
  frameOriginY: { value: 45 },
  maskedRadius: { value: ["layerMinXMinYCorner", "layerMaxXMaxYCorner"] },
  contextFilter: {
    value: { filter: api("SwiftUICore.GraphicsContext.Filter.contrast(_:)", { amount: { value: 1.5 } }) },
  },
  filterAmount: { value: 0.5 },
  filterHue: { value: 90 },
  filterBlur: dp(3),
  filterAdd: { value: 0.25 },
  share: { value: 0.25 },
  exponent: { value: 0.5 },
  scriptSteps: { value: 1 },
  strokePercent: { value: -3 },
  strokeOnly: { value: 3 },
  underlineLine: { value: ["single", "patternDot"] },
  underlineStyle: { value: ["single", "patternDot"] },
  lineHeightFactor: { value: 1.5 },
  appleLineHeight: api("Foundation.AttributedString.LineHeight.multiple(factor:)", {
    factor: { value: 1.5 },
  }),
  gridItems: {
    value: [
      item(api("SwiftUI.GridItem.Size.fixed(_:)", { size: dp(40) })),
      item(api("SwiftUI.GridItem.Size.flexible(minimum:maximum:)")),
    ],
  },
};
KINDS.gridItemGap = KINDS.gridItems;

/** The sample of one value kind, or nothing for a kind of another platform. */
export const appleSample = (kind) =>
  Object.hasOwn(KINDS, kind) ? structuredClone(KINDS[kind]) : undefined;

/** The sample of one argument of a value that reads several. */
export const appleRole = (kind, name) => {
  if (kind === "bezierDash") return { pattern: dp([2, 5, 3]), count: { value: 3 }, phase: dp(-1) }[name];
  if (kind === "pathTrim") return { from: { value: 0.25 }, to: { value: 0.75 } }[name];
  if (kind === "shapePath") return { shape: insetCapsule, rect: { value: { x: 0, y: 0, width: 100, height: 60 } } }[name];
};

/** The laid-out size that the value of a write follows from. */
export const appleSize = (write) =>
  ["outlineClip", "outlineBox"].includes(write.kind) ? { size: { width: 100, height: 60 } } : {};

/** Facts next to a sample that its entry reads. */
export const appleCompanions = (entry) =>
  entry.writes?.some((write) => write.kind === "maskedRadius")
    ? [[entry.writes[0].radius, dp(12)]]
    : [];
