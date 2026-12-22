// Helpers the control builders share.
import { SIZES } from "./facts.mjs";

/// The sizes that no `when` entry names, which the plain style draws.
export const plain = (entries) =>
  SIZES.filter((size) => !entries.some((entry) => entry.if.includes(`size:${size}`)));

export const INACTIVE = {
  what: "The look of a control in an inactive window, where AppKit draws accent colors in gray",
};

export const text = (name, slot) => ({ name, style: { whiteSpace: "nowrap" }, slot });

/// A style without some of its keys.
export const without = (style, ...keys) =>
  Object.fromEntries(Object.entries(style).filter(([key]) => !keys.includes(key)));
