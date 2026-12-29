// Node owns the live converter records and the reentrant tint callback.
import { project } from "./rust.mts";
import { tintColor } from "./tree.mts";
import { Missing } from "./missing-fact.mts";

const action = (name: string) => (found: object, value: unknown, context?: object) => {
  const answer = project("content_item", name, found, value, context, tintColor);
  if (answer?.missing) throw new Missing(answer.missing);
  return answer;
};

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
