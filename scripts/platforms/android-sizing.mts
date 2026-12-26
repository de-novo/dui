// Layoutlib reports a one-device-pixel stride for a TextView with uniform
// fitting and no preset or explicit stride. Model px are logical pixels.
type Write = {
  property: string;
  from: unknown;
  value: { kind: string; value: unknown; unit?: string };
};
export function textSizeStep(
  style: Write[],
  tag: string,
  attributes: Record<string, string>,
  density?: number,
) {
  if (tag !== "TextView" && tag !== "android.widget.TextView") return;
  if (!density || !Number.isFinite(density) || density <= 0 || !Number.isFinite(1 / density))
    return;
  const explicit = style.findLast((d) => d.property === "textFitStep");
  if (
    explicit?.value.kind === "length" &&
    explicit.value.unit === "px" &&
    typeof explicit.value.value === "number" &&
    attributes.autoSizeStepGranularity?.endsWith("px")
  ) {
    const logical = explicit.value.value / density;
    if (Number.isFinite(logical)) explicit.value = { ...explicit.value, value: logical };
    return;
  }
  if (
    attributes.autoSizeTextType !== "uniform" ||
    Object.hasOwn(attributes, "autoSizeStepGranularity") ||
    Object.hasOwn(attributes, "autoSizePresetSizes")
  )
    return;
  if (style.some((d) => d.property === "textFitStep" || d.property === "textFitSizes")) return;
  const mode = style.findLast((d) => d.property === "textFit");
  if (mode?.value.kind === "keyword" && mode.value.value === "grow-shrink")
    style.push({
      property: "textFitStep",
      value: { kind: "length", unit: "px", value: 1 / density },
      from: mode.from,
    });
}
