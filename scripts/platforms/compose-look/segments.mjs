import { android } from "../../../adapters/native-map/rust.mts";
const { answer, extend, part } = android.compose;
// A segmented button in the `compose` look. Its segments are as wide as the widest label with
// the check beside it, chosen or not: without the check, its room is shared by both sides of
// the label. Neighbors share the line between them, so a segment is counted here from its
// left line up to the next one, and the outline of the row closes the last one.

const ROW = "segmented-control-compose";
const NO_COLOR = "#00000000";

/// What the picture says about the room of a check: the row has as many equal segments as
/// labels, and the widest label is the only content of its own segment.
function checkRoom({ geometry, parts }, { border, paddingX }) {
  const labels = parts.labels.map(({ frame }) => frame.width);
  const segment = (geometry.ownFrame.width + border * (labels.length - 1)) / labels.length;
  return segment - 2 * paddingX - Math.max(...labels);
}

export const segment = (base, facts, tokens, { controls }) =>
  extend(base, ({ root }) => {
    const { paddingX, gap } = root.style;
    const { border } = part(controls["segmented-control"].root, "outline").style;
    const room = checkRoom(facts.cases[ROW], { border, paddingX });
    const { square } = part(root, "check").style;
    if (room !== square + gap) throw new Error(`a check has ${room} dp in the picture, not ${square + gap}`);
    // Compose counts the room from the outer sides of both lines; only the left one is here.
    const beside = paddingX - border;
    root.style.paddingX = beside;
    const disabled = tokens.of(answer(facts, ROW, (one) => one.colors.disabledActiveContainer));
    root.when.push(
      { if: [], style: { paddingEnd: beside } },
      { if: ["!selected", "!slot:icon"], style: { paddingStart: beside + room / 2, paddingEnd: beside + room / 2 } },
      { if: ["selected", "disabled"], style: { background: disabled } },
    );
  });

export const segmentedControl = (base) =>
  extend(base, ({ root }) => {
    const { border } = part(root, "outline").style;
    const item = part(root, "item");
    for (const { style } of item.when) for (const side of ["marginStart", "marginEnd"]) delete style[side];
    item.style = { borderLeftWidth: border, borderLeftStyle: "solid", borderLeftColor: NO_COLOR };
    root.style.paddingEnd = border;
  });
