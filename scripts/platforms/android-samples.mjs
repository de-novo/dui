// Sample values for the value kinds of Android view attributes and Jetpack Compose inputs.
// Inputs whose meaning depends on the owning view, its container or another attribute have
// a complete fact in `FACTS`, with the other facts of the element under `with`.
import { OPEN_ANDROID_SAMPLES } from "./open-android-samples.mjs";

const ink = [0, 1, 254, 255];
const dp = (value) => ({ value, unit: "dp" });
const px = (value) => ({ value, unit: "px" });
const plain = (value) => ({ value });
const rounded = (value) => ({
  value: {
    shape: "RoundedCornerShape",
    corners: {
      topStart: dp(value),
      topEnd: dp(value),
      bottomEnd: dp(value),
      bottomStart: dp(value),
    },
  },
});
const gradient = plain({ brush: "horizontalGradient", colors: [ink, [0, 0, 255, 255]] });
const card = plain({
  drawable: "shape",
  solid: [255, 255, 255, 255],
  corners: { radius: dp(8) },
  stroke: { width: dp(1), color: ink },
});
const image = plain({ drawable: "image", path: "res/drawable/hero.png" });
const line = plain({ drawable: "shape", solid: ink, size: { width: dp(1), height: dp(1) } });

const KINDS = {
  ...OPEN_ANDROID_SAMPLES,
  // A foreground covers the whole box, so its sample is a translucent color.
  androidDrawable: ({ aspect }) => (aspect === "foreground" ? plain([0, 0, 0, 128]) : card),
  composeAlign: ({ axis }) =>
    plain(axis === "horizontal" ? "CenterHorizontally" : "CenterVertically"),
  composeArrange: () => plain("SpaceBetween"),
  composeAxes: () => plain([{ axis: "wght", value: 650 }]),
  composeBlur: () => dp(4),
  composeBrushColor: () => plain(ink),
  composeCells: () => plain({ cells: "Fixed", count: 2 }),
  composeClip: () => rounded(8),
  composeCorner: () => rounded(8),
  composeCornerSize: () => dp(8),
  composeCornerStyle: () => rounded(8),
  composeCornerBasis: () => rounded(8),
  composeOutline: () => rounded(8),
  composeShareBasis: () => ({ value: 25, unit: "percent" }),
  composeDrawStyle: () => plain({ width: px(2) }),
  composeFill: () => gradient,
  composeFilter: () =>
    plain({ filter: "lighting", multiply: [128, 128, 128, 255], add: [0, 0, 0, 255] }),
  composeFraction: () => plain(1),
  composeGap: () => plain({ row: dp(4), column: dp(8) }),
  composeInk: () => plain(ink),
  composeLineHeight: () => ({ value: 24, unit: "sp" }),
  composeLocale: () => plain("ko-KR"),
  composeMask: () => plain("*"),
  composePosition: () => plain("Center"),
  composeRatio: () => plain("Center"),
  composeShadow: () => px({ offset: { x: 1, y: 2 }, color: ink, blurRadius: 3 }),
  composeShadowList: () =>
    plain([
      { radius: dp(4), color: plain(ink) },
      { radius: dp(8), spread: dp(1), offset: { x: dp(0), y: dp(2) }, color: plain([0, 0, 0, 64]) },
    ]),
  composeSigma: () => dp(8),
  composeSkew: () => plain(0.25),
  composeTextBrush: () => gradient,
  composeTint: () => plain({ filter: "tint", color: ink, blendMode: "SrcAtop" }),
  composeTracks: () => plain([dp(40), { fr: 1 }]),
  contentTracks: () => plain(2),
  fontSettings: ({ axes }) => plain(axes ? "'wght' 650" : "'smcp' on, 'liga' 0"),
  inward: () => dp(2),
  pixels: () => plain(12),
};

/** A sample value of one Android or Compose kind. */
export const androidSample = (write) =>
  Object.hasOwn(KINDS, write.kind) ? KINDS[write.kind](write) : undefined;

const ROLES = {
  brush: gradient,
  alpha: plain(0.5),
  radius: dp(4),
  spread: dp(1),
  x: dp(1),
  y: dp(2),
  color: plain(ink),
  blendMode: plain("SrcOver"),
  shape: rounded(8),
  elevation: px(2),
  rotationZ: plain(15),
  rotationX: plain(30),
  rotationY: plain(0),
  scaleX: plain(2),
  scaleY: plain(1),
  cameraDistance: plain(8),
  translationX: px(4),
  translationY: px(0),
  first: { value: 24, unit: "sp" },
  rest: { value: 8, unit: "sp" },
  painter: image,
  scale: plain("Crop"),
  alignment: plain("Center"),
  left: dp(8),
  right: dp(8),
  height: { value: 24, unit: "sp" },
  mode: plain("Hidden"),
  mask: plain("*"),
};
const WITH_ROLES = new Set([
  "composeBlur",
  "composeBoxShadow",
  "composeCorner",
  "composeCornerStyle",
  "composeCornerBasis",
  "composeOutline",
  "composeIndent",
  "composeInset",
  "composeLayer",
  "composeLineHeight",
  "composeMask",
  "composeOffset",
  "composePainter",
  "composeSigma",
  "composeTextBrush",
]);
/** A sample of one named role of a kind that takes several arguments. */
export function androidRole(kind, name) {
  if (!WITH_ROLES.has(kind)) return;
  if (kind === "composeLineHeight" && name === "mode") return plain("Fixed");
  if ((kind === "composeBlur" || kind === "composeSigma") && ["x", "y"].includes(name))
    return dp(4);
  return ROLES[name];
}

const attr = (name, value, unit) => ({ platform: "Android", path: "R.attr." + name, value, unit });
const row = { owner: "LinearLayout", with: [attr("orientation", "horizontal")] };
const M3 = "Compose/androidx.compose.material3.";
const LAYOUT = "Compose/androidx.compose.foundation.layout.";
const BORDER = "Compose/androidx.compose.foundation.BorderKt.border";
const STYLE = "Compose/androidx.compose.foundation.style.PlacementModifierScope.";
const A = "Android/R.attr.";
const scrollbar = (axis) => ({
  with: [
    { platform: "Compose", path: M3.slice(8) + "NonInteractiveScrollbar.orientation", value: axis },
  ],
});

const FACTS = {
  [A + "background"]: [plain(ink), card, image],
  [A + "backgroundTint"]: [{ value: ink, with: [attr("background", [255, 255, 255, 128])] }],
  [A + "baselineAligned"]: [{ value: true, ...row }],
  [A + "columnWidth"]: [{ ...dp(80), with: [attr("numColumns", 3)] }],
  [A + "divider"]: [
    { ...line, ...row },
    { ...line, owner: "ListView" },
  ],
  [A + "dividerPadding"]: [{ ...dp(4), ...row }],
  [A + "fillViewport"]: [{ value: true, owner: "ScrollView" }],
  [A + "gravity"]: [
    { value: "center_vertical|end", ...row },
    { value: "center", owner: "TextView" },
  ],
  [A + "height"]: [{ ...dp(40), owner: "TextView" }],
  [A + "width"]: [{ ...dp(40), owner: "TextView" }],
  [A + "horizontalDivider"]: [line],
  [A + "verticalDivider"]: [line],
  [A + "childIndicatorEnd"]: [
    { ...dp(48), direction: "ltr", with: [attr("childIndicatorStart", 8, "dp")] },
  ],
  [A + "childIndicatorRight"]: [{ ...dp(48), with: [attr("childIndicatorLeft", 8, "dp")] }],
  [A + "indicatorEnd"]: [{ ...dp(48), direction: "ltr", with: [attr("indicatorStart", 8, "dp")] }],
  [A + "indicatorRight"]: [{ ...dp(48), with: [attr("indicatorLeft", 8, "dp")] }],
  [A + "inputType"]: [plain("textPassword"), plain("textMultiLine")],
  [A + "layout_gravity"]: [
    { value: "center_horizontal", container: { tag: "LinearLayout", orientation: "vertical" } },
    { value: "bottom|end", container: { tag: "FrameLayout" } },
  ],
  [A + "numColumns"]: [
    plain(3),
    { value: 2, with: [attr("columnWidth", 80, "dp"), attr("stretchMode", "none")] },
  ],
  [A + "orientation"]: [{ value: "vertical", owner: "LinearLayout" }],
  [A + "ems"]: [plain(10)],
  [A + "maxEms"]: [plain(10)],
  [A + "minEms"]: [plain(10)],
  [A + "requiresFadingEdge"]: [plain("vertical")],
  [A + "scrollbars"]: [plain("none"), plain("vertical")],
  [A + "showDividers"]: [{ value: "middle", ...row }],
  [A + "singleLine"]: [{ value: true, owner: "TextView" }],
  [A + "translationZ"]: [{ ...dp(4), with: [attr("elevation", 2, "dp")] }],
  [LAYOUT + "SizeKt.fillMaxWidth"]: [
    plain({ fraction: plain(1) }),
    { value: { fraction: plain(0.5) }, parent: "column" },
  ],
  [LAYOUT + "SizeKt.fillMaxHeight"]: [
    plain({ fraction: plain(1) }),
    { value: { fraction: plain(0.5) }, parent: "row" },
  ],
  [LAYOUT + "SizeKt.wrapContentWidth"]: [plain({})],
  [LAYOUT + "SizeKt.wrapContentHeight"]: [plain({})],
  [LAYOUT + "SizeKt.wrapContentSize"]: [plain({})],
  [LAYOUT + "BoxScope.align"]: [plain({ alignment: plain("BottomEnd") })],
  [LAYOUT + "BoxKt.Box"]: [plain({ contentAlignment: plain("BottomEnd") })],
  [LAYOUT + "GridScope.gridItem"]: [
    plain({
      row: plain(1),
      column: plain(2),
      rowSpan: plain(1),
      columnSpan: plain(2),
      alignment: plain("BottomEnd"),
    }),
  ],
  [LAYOUT + "OffsetKt.offset"]: [{ value: { x: dp(4), y: dp(8) }, direction: "ltr" }],
  [BORDER]: [
    { value: { width: dp(2), color: plain(ink), shape: rounded(8) } },
    { value: { "border.width": dp(2), "border.brush": plain(ink) } },
  ],
};
for (const side of ["Top", "Bottom", "Start", "End", "Left", "Right"])
  FACTS[A + "layout_alignParent" + side] = [{ value: true, direction: "ltr" }];
for (const name of ["thickness", "thumbMinLength", "mainAxisTrackInset", "crossAxisTrackInset"])
  FACTS[M3 + "NonInteractiveScrollbar." + name] = ["Vertical", "Horizontal"].map((axis) => ({
    ...dp(4),
    ...scrollbar(axis),
  }));
FACTS[M3 + "NonInteractiveScrollbar.thumbMaxLengthFraction"] = ["Vertical", "Horizontal"].map(
  (axis) => ({ ...plain(0.5), ...scrollbar(axis) }),
);
for (const side of ["right", "bottom"]) FACTS[STYLE + side] = [{ ...dp(8), direction: "ltr" }];

/** Complete sample facts of one input, or nothing when its kinds say enough. */
export const androidFacts = (input) => FACTS[input];
