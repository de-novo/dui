// A view that draws a frame around its picture. The frame is a control, and the picture stands
// in the room that the control leaves: a `$frame` rule of rules/input/content.v1.json names the
// argument that chooses the frame, and what the view says of the picture rather than of itself.
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The view as a control around its picture, or the view itself without a frame. `cell` holds
 * the values that the view leaves to its cell. */
export function framed(view, { by, of, control, slot, picture, declares }) {
  const { [by]: own, cell, ...rest } = view.arguments ?? {};
  const { [by]: ofCell, ...ofPicture } = cell?.arguments ?? {};
  const variant = of[lastName(own ?? ofCell)];
  if (!variant) return view;
  const { arguments: _, facts = [], children: _children, content: _content, ...outer } = view;
  const isOfPicture = ({ path }) => picture.includes(lastName(path));
  const inner = { type: view.type, arguments: { ...ofPicture, ...rest }, facts: facts.filter(isOfPicture), declares };
  return { ...outer, facts: facts.filter((fact) => !isOfPicture(fact)), control: { kind: control, variant }, slots: { [slot]: [inner] } };
}
