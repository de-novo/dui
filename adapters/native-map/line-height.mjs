// SwiftUI `AttributedString.LineHeight` as the model's `lineHeight`. The reference
// (developer.apple.com/documentation/foundation/attributedstring/lineheight) says:
// - `multiple(factor:)`: "Constant line height based on a multiple of the point size",
//   the CSS number line height;
// - `exact(points:)`: "Constant line height based on a fixed total", a length;
// - `variable`: "Variable line height based on font metrics", the font's own (`normal`).
// `loose`, `normal` and `tight` are multiples the reference does not give, and
// `leading(increase:)` does not say what the increase is added to, so they stay unresolved.
import { typeOf } from "./value-types.mjs";

const finite = (arg) =>
  arg && arg.unit === undefined && Number.isFinite(arg.value) ? arg.value : undefined;

export function appleLineHeight(value, unit) {
  if (unit !== undefined) return;
  if (value === "variable") return { kind: "keyword", value: "normal" };
  if (typeOf(value) !== "lineHeight") return;
  const keys = Object.keys(value);
  if (keys.length !== 1) return;
  const factor = finite(value.multiple);
  if (keys[0] === "multiple" && factor !== undefined && factor >= 0)
    return { kind: "number", value: factor };
  const exact = value.exact;
  if (
    keys[0] === "exact" &&
    exact?.unit === "dp" &&
    Number.isFinite(exact.value) &&
    exact.value >= 0
  )
    return { kind: "length", value: exact.value, unit: "dp" };
}

// `NSParagraphStyle.lineHeightMultiple` as the model's `lineHeightMultiple`. The reference
// (developer.apple.com/documentation/uikit/nsparagraphstyle/lineheightmultiple): "multiplies
// the natural line height of the receiver by this factor (if positive)", default 0.0. A
// factor that is not positive leaves the natural line height, `none`.
export function lineHeightFactor(value, unit) {
  if (unit !== undefined || !Number.isFinite(value)) return;
  return value > 0 ? { kind: "number", value } : { kind: "keyword", value: "none" };
}
