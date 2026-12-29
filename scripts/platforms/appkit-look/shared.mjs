// Helpers the control builders share.
import { SIZES, sizeName } from "../../../target/look-tools/look-facts.cjs";

/// The sizes that no `when` entry names, which the plain style draws.
export const plain = (entries) =>
  SIZES.map(sizeName).filter((size) => !entries.some((entry) => entry.if.includes(`size:${size}`)));

/// A part whose colors change in an inactive window, from `twins` (token to the token of
/// the inactive window): after each style that names such a token comes the same
/// condition with `inactive`, so a later, narrower condition still wins. The light along the
/// edge of glass is out there unless its color has a twin: the hosts read the fill at the edge.
export function withInactive(part, twins) {
  const same = (one, other) => JSON.stringify(one) === JSON.stringify(other);
  const twin = (value) =>
    JSON.parse(JSON.stringify(value).replace(/\$([A-Za-z]+)/g, (all, token) => (twins[token] ? `$${twins[token]}` : all)));
  const goesOut = (key, { surfaceReflection }) => key === "surfaceLighting" && same(twin(surfaceReflection ?? ""), surfaceReflection ?? "");
  const swap = (style) => {
    const changed = Object.entries(style ?? {})
      .map(([key, value]) => [key, goesOut(key, style) ? "none" : twin(value)])
      .filter(([key, value]) => !same(value, style[key]));
    return changed.length ? Object.fromEntries(changed) : null;
  };
  const when = [];
  const own = swap(part.style);
  if (own) when.push({ if: ["inactive"], style: own });
  for (const entry of part.when ?? []) {
    when.push(entry);
    const style = swap(entry.style);
    if (style && !entry.if.includes("inactive")) when.push({ if: [...entry.if, "inactive"], style });
  }
  const out = { ...part };
  if (when.length) out.when = when;
  // Keyframes have no conditions of their own, so a motion in such a color exists twice.
  if (part.moves) {
    out.moves = part.moves.flatMap((one) => {
      const { only = [], ...motion } = one;
      return same(one, twin(one)) ? [one] : [{ only: [...only, "!inactive"], ...motion }, { only: [...only, "inactive"], ...twin(motion) }];
    });
  }
  if (part.parts) out.parts = part.parts.map((child) => withInactive(child, twins));
  return out;
}

export const text = (name, slot) => ({ name, style: { whiteSpace: "nowrap" }, slot });

/// A part whose text can be selected. In the dark the selected text is white, whatever color it
/// has; in the light it keeps its own.
export const selectable = (part) => ({
  ...part,
  selection: { background: "$selectedText" },
  when: [...(part.when ?? []), { if: ["inactive"], selection: { background: "$unemphasizedSelectedText" } }, { if: ["scheme:dark"], selection: { color: "#ffffff" } }],
});

/// A style without some of its keys.
export const without = (style, ...keys) =>
  Object.fromEntries(Object.entries(style).filter(([key]) => !keys.includes(key)));
