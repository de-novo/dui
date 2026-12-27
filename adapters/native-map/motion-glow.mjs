// Preserve the same color reader as the other edge and veil effects.
import { opaque } from "./motion-colors.mjs";
import { motion } from "./motion-table.mjs";

export function glowMotion(platform, glow, values, { side, trigger, velocity }) {
  const color = opaque(values[glow.color], glow.color);
  const inset = values[glow.inset]?.[side] ?? undefined;
  return { trigger, ...motion({ solve: { sample: "glow" } }, { platform, glow, color, inset, side, velocity }) };
}
