// Parts and rules the builders share.

/// The opacity libadwaita documents for a disabled control and for dimmed icons in a field.
export const DISABLED = 0.5;
/// A control without a box of its own is dimmer when disabled.
export const FLAT_DISABLED = 0.3;
/// The opacity of the text that stands in an empty field and of the number beside a slider.
export const FAINT = 0.55;
/// Where the middle leaves half a point, most labels start at the point before it. The title of a
/// window (`title-bar`: 132.5 is at 133) and the value over a slider (70.5 is at 71) start at the
/// one after it.
export const HALF_ON = "text-nearest-point";
/// The tabs of a page are all as wide as the widest: `page` has two of 54 with words of 29 and 30.
export const ALIKE_WIDE = { display: "grid", gridAutoFlow: "column", gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] } };

export const text = (name, slot = name) => ({ name, style: { whiteSpace: "nowrap" }, slot });
/// What the look says of a mark in the place of the toolkit's own artwork, which is never copied.
export const standsInFor = (artwork) => `${artwork} is artwork of the toolkit, which dui does not have; a plain shape of dui stands in for it`;

/// The text of an editor, which opens with all of it selected. GTK paints the selection over the
/// letters in Adwaita and under them in its own theme.
export function selectedText(conditions, isUnder = false) {
  const selection = { name: "selection", style: { position: "absolute", inset: 0, background: "$nameSelected" } };
  const words = { name: "words", style: { whiteSpace: "nowrap", ...(isUnder ? { position: "relative" } : {}) }, slot: "text" };
  return { name: "selected", only: conditions, style: { position: "relative" }, parts: isUnder ? [selection, words] : [words, selection] };
}
export const icon = (name, slot = name) => ({ name, style: { square: 16 }, slot });
export const mark = (name, glyph, more = {}) => ({ name, style: { square: 16, ...more }, glyph });

/// The ring of a focused control, two points wide: inside the edge of the control, or one
/// point away from it.
const RING = 2;
const APART = 1;
export const ringInside = (color) => ({ boxShadow: `inset 0px 0px 0px ${RING}px ${color}` });
export const ringOutside = (color, radius, conditions = ["focused"]) => ({
  name: "ring",
  only: conditions,
  style: { inset: -(RING + APART), border: RING, borderColor: color, borderRadius: radius + RING + APART },
});

/// The shadow under the knob of a switch or a slider, fitted to the pictures below and beside
/// it.
export const KNOB_SHADOW = "0px 2px 4px 0px #00000033";
export const KNOB_EDGE = "0px 0px 0px 1px #0000001a";

/// The same picture in every state the look does not name.
export const look = (root, open = []) => ({ source: "measured", ...(open.length ? { open: open.map((what) => (typeof what === "string" ? { what } : what)) } : {}), root });

/// The digits of a calendar are all as wide as one another.
export const TABULAR = { fontFeatures: { kind: "fontFeatures", settings: [{ tag: "tnum", value: 1 }] } };
