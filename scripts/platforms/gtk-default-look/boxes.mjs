// The boxes of GTK's own theme: an edge of one point, a fill graded from top to bottom, one
// line of shadow below, and a ring that lies on the edge while the control has the focus.
export const EDGE = 1;
export const SHADOW = "0px 1px 0px 0px #00000011";
export const NONE = "none";

export {
  gtkFlat as flat,
  gtkFillOf as fillOf,
  gtkGraded as graded,
  gtkBox as box,
  gtkRing as ring,
  gtkInnerRing as innerRing,
} from "../../../target/look-tools/look-facts.cjs";

export const disabled = { if: ["disabled"], style: { color: "$dimText" } };
