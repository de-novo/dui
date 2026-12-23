// Helpers the control builders share.
import { SIZES, sizeName } from "./facts.mjs";

/// The sizes that no `when` entry names, which the plain style draws.
export const plain = (entries) =>
  SIZES.map(sizeName).filter((size) => !entries.some((entry) => entry.if.includes(`size:${size}`)));

/// A part whose colors change in an inactive window, from `twins` (token to the token of
/// the inactive window): after each style that names such a token comes the same
/// condition with `inactive`, so a later, narrower condition still wins.
export function withInactive(part, twins) {
  const swap = (style) => {
    const changed = {};
    for (const [key, value] of Object.entries(style ?? {})) {
      if (typeof value !== "string") continue;
      const swapped = value.replace(/\$([A-Za-z]+)/g, (all, token) => (twins[token] ? `$${twins[token]}` : all));
      if (swapped !== value) changed[key] = swapped;
    }
    return Object.keys(changed).length ? changed : null;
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
  if (part.parts) out.parts = part.parts.map((child) => withInactive(child, twins));
  return out;
}

/// What the host does not measure in an inactive window: the title color on a control
/// that AppKit fills with the accent color while the window is active.
export const inactiveTitle = (...conditions) => ({
  if: [...conditions, "inactive"],
  what: "The title color in an inactive window, which the host does not measure",
});

export const text = (name, slot) => ({ name, style: { whiteSpace: "nowrap" }, slot });

/// A style without some of its keys.
export const without = (style, ...keys) =>
  Object.fromEntries(Object.entries(style).filter(([key]) => !keys.includes(key)));
