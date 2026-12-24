// A gradient that masks a view shows as much of it as the gradient is opaque. Its colors do not
// count, and so neither does how a platform mixes them. SwiftUI and `CAGradientLayer` run evenly
// from one opacity to the next (measured with ImageRenderer and UIKit, macOS 26.5).
import { isColor } from "./native-shapes.mjs";

/** The gradient in black, with the opacities of its colors. */
export function onlyAlpha(gradient) {
  const { colors } = gradient ?? {};
  if (!Array.isArray(colors) || !colors.every(isColor)) return;
  return { ...gradient, colors: colors.map(([, , , alpha]) => [0, 0, 0, alpha]) };
}
