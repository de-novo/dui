// The numeric zoom solver sees measured rectangles and material names.
// Retain the SDK's original view and a single timing object for all parts.
import { motion } from "./motion-table.mjs";

const rectangle = (value) => value && ({
  x: value.x, y: value.y, width: value.width, height: value.height,
});

export function zoomEffects(rule, values, phase, context) {
  const { size, source, origin, background, cornerRadius, colorScheme } = context;
  const effect = values[rule.effect];
  const { timing, effects } = motion({ solve: "zoom" }, {
    phase, rule, origin, background, cornerRadius, colorScheme,
    size: rectangle(size),
    source: { ...rectangle(source), cornerRadius: source?.cornerRadius, background: source?.background },
    node: !!source?.node,
    aligned: rectangle(values[rule.aligned]),
    shade: values[rule.shade],
    effect: effect ? { type: effect.type, style: String(effect.arguments?.style) } : undefined,
  });
  return effects.map((item) => {
    if (item.part?.id.startsWith("zoom-element-")) item.part.copyOf = source.node;
    return { phase, timing, ...item };
  });
}
