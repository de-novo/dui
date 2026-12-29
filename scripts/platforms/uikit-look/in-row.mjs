// A control in a row of a List of SwiftUI. Under Mac Catalyst the row grows with the control; on an
// iPhone the control reaches into the space around the content, and the row stays as high as one
// with a line of text.
import { round } from "../../../target/look-tools/look-facts.cjs";

const FORM = "list.inset-grouped.form";
/// The rows of the form, by the control in each.
const ROW = { switch: 2, "drop-down-list": 3, stepper: 4 };

/// The height that the row leaves to its content.
export function roomInRow(facts, kind) {
  const { top, bottom } = facts.case("list-row").parts.margins;
  return round(facts.case(FORM).parts.places.rows[ROW[kind]].height - top - bottom);
}

/// What the part of a control with this height has in such a row.
export function reachingOver(facts, kind, height) {
  const room = roomInRow(facts, kind);
  return room < height ? { marginY: round((room - height) / 2) } : {};
}
