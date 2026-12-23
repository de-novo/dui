// Sample values for the kinds of `adapters/native-map/open-android-kinds.mjs`.
const dp = (value) => ({ value, unit: "dp" });
const plain = (value) => ({ value });
const ink = [0, 1, 254, 255];
const ramp = {
  type: "linear",
  line: "vertical",
  startRadius: dp(0),
  endRadius: dp(12),
};
const bullet = {
  "bullet.shape": plain({ shape: "RoundedCornerShape", corners: 50 }),
  "bullet.width": { value: 0.25, unit: "em" },
  "bullet.height": { value: 0.25, unit: "em" },
  "bullet.padding": { value: 0.25, unit: "em" },
};
const wide = { platform: "Android", path: "R.attr.useBoundsForWidth", value: true };

/** Sample facts by input, for those whose first value alone is not a complete call. */
export const OPEN_ANDROID_INPUTS = {
  "Android/R.attr.shiftDrawingOffsetForStartOverhang": [{ value: true, with: [wide] }],
  "Compose/androidx.compose.ui.draw.BlurScope.blurRadiusSpec": [plain(ramp)],
  "Compose/androidx.compose.ui.text.BackgroundAnnotation.spread": [
    plain({ left: dp(2), top: dp(1), right: dp(2), bottom: dp(1) }),
  ],
  "Compose/androidx.compose.material3.DefaultTooltipCaretShape.caretSize": [
    plain({ width: dp(16), height: dp(8) }),
  ],
  "Compose/androidx.compose.ui.lighting.IlluminationModifierKt.illuminate": [
    plain({
      lights: plain([
        { type: "distant", color: ink, intensity: 0.5, directionX: 0, directionY: -1, directionZ: 1 },
      ]),
      surfaceMaterial: plain({ specular: { color: ink, shininess: 20 } }),
      "surfaceGeometrySpec.shape": plain("RectangleShape"),
      "surfaceGeometrySpec.relief": plain("convex"),
      "surfaceGeometrySpec.thickness": dp(4),
      "surfaceGeometrySpec.bevelWidth": dp(6),
      blendMode: plain("Plus"),
    }),
  ],
  "Compose/androidx.compose.ui.lighting.IlluminationScope.surfaceGeometrySpec": [
    plain({ relief: plain("flat"), shape: plain("RectangleShape"), thickness: dp(4) }),
  ],
  ...Object.fromEntries(
    ["withBulletList", "withBulletListItem", "addBullet", "pushBullet"].map((name) => [
      "Compose/androidx.compose.ui.text.AnnotatedString.Builder." + name,
      [plain(bullet)],
    ]),
  ),
};

export const OPEN_ANDROID_SAMPLES = {
  textSizes: () => plain([dp(12), dp(16), dp(24)]),
  shadowAlpha: () => plain(0.03),
  edgeLines: () => plain(["top", "bottom"]),
  blurRamp: () => plain(ramp),
  layerOffset: () => plain({ offset: { x: 4, y: 8 } }),
  bulletAlpha: () => plain(0.5),
  strokePart: () => plain({ width: dp(4), cap: "Round" }),
};
