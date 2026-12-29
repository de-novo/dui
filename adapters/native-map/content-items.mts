// Node owns the live converter records and the reentrant tint callback.
import { project } from "./rust.mts";
import { tintColor } from "./tree.mts";

const action = (name: string) => (found: object, value: unknown, context: object) =>
  project("content_item", name, found, value, context, tintColor);

export const sharedItems = action("sharedItems");
export const paletteActions = { swatches: action("swatches") };
export const gtkCellActions = { numberCell: action("numberCell") };
export const cellPulseActions = { bounces: action("bounces"), turns: action("turns") };
export const edgeActions = { offsets: action("offsets"), equalWidths: action("equalWidths") };
export const stripActions = { widthOf: action("widthOf"), shareOf: action("shareOf") };
export const plainButtonActions = {
  insets: action("insets"),
  titleShadow: action("titleShadow"),
  shadowOffset: action("shadowOffset"),
};
