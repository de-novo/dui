// Parts and rules the builders share.

/// The opacity libadwaita documents for a disabled control and for dimmed icons in a field.
export const DISABLED = 0.5;
export const disabled = { if: ["disabled"], style: { opacity: DISABLED } };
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

export {
  gtkLook as look,
  gtkText as text,
  gtkIcon as icon,
  gtkMark as mark,
  gtkSelected as selectedText,
  gtkRingInside as ringInside,
  gtkRingOutside as ringOutside,
} from "../../../target/look-tools/look-facts.cjs";

/// The shadow under the knob of a switch or a slider, fitted to the pictures below and beside
/// it.
export const KNOB_SHADOW = "0px 2px 4px 0px #00000033";
export const KNOB_EDGE = "0px 0px 0px 1px #0000001a";

/// The digits of a calendar are all as wide as one another.
export const TABULAR = { fontFeatures: { kind: "fontFeatures", settings: [{ tag: "tnum", value: 1 }] } };
