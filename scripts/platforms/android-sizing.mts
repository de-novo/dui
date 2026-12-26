// Layoutlib reports a one-device-pixel stride for a TextView with uniform
// fitting and no preset or explicit stride. Model px are logical pixels.
type Write = {
  property: string;
  from: unknown;
  value: { kind: string; value: unknown; unit?: string };
};
const dimensions = new Map([
  ["fontSize", "textSize"],
  ["textFitMinimumSize", "autoSizeMinTextSize"],
  ["textFitMaximumSize", "autoSizeMaxTextSize"],
  ["textFitStep", "autoSizeStepGranularity"],
]);

export function textSizing(
  style: Write[],
  tag: string,
  attributes: Record<string, string>,
  density?: number,
) {
  if (tag !== "TextView" && tag !== "android.widget.TextView") return;
  if (!density || !Number.isFinite(density) || density <= 0 || !Number.isFinite(1 / density))
    return;
  // The converter retains the source unit. Only literal device pixels
  // change here. Keep theme defaults, resources and scaled units intact.
  for (const declaration of style) {
    const attribute = dimensions.get(declaration.property);
    if (!attribute || !/^\d+(?:\.\d+)?px$/.test(attributes[attribute] ?? "")) continue;
    const v = declaration.value;
    if (v.kind !== "length" || v.unit !== "px" || typeof v.value !== "number") continue;
    const logical = v.value / density;
    if (Number.isFinite(logical)) declaration.value = { ...v, value: logical };
  }
  const mode = style.findLast((d) => d.property === "textFit");
  if (
    attributes.autoSizeTextType !== "uniform" ||
    mode?.value.kind !== "keyword" ||
    mode.value.value !== "grow-shrink"
  )
    return;
  // The SDK TextPaint reports subpixel text disabled at both densities.
  // Position each glyph on the device grid after shaping and kerning.
  if (!style.some((d) => d.property === "glyphPlacement"))
    style.push({
      property: "glyphPlacement",
      value: { kind: "keyword", value: "pixel" },
      from: mode.from,
    });
  if (
    Object.hasOwn(attributes, "autoSizeStepGranularity") ||
    Object.hasOwn(attributes, "autoSizePresetSizes")
  )
    return;
  if (style.some((d) => d.property === "textFitStep" || d.property === "textFitSizes")) return;
  style.push({
    property: "textFitStep",
    value: { kind: "length", unit: "px", value: 1 / density },
    from: mode.from,
  });
}
