// Node owns the live converter records, the exception and the reentrant tint callback.
import { checkedProject } from "./rust.mts";
import { tintColor } from "./tree.mts";
import { Missing } from "./missing-fact.mts";

const ports = { missing: (message: string) => new Missing(message) };
const action = (name: string) => (found: object, value: unknown, context?: object) =>
  checkedProject("item_action", name, found, value, context, tintColor, ports);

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
export const attachedImageActions = {
  attachedAt: action("attachedAt"),
  insetBeside: action("insetBeside"),
};
export const sceneWindowActions = { opensAt: action("opensAt"), zoomsTo: action("zoomsTo") };
export const pagingActions = { paging: action("paging") };
export const browse = action("browse");
