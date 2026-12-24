// What the share sheet of iOS says about an item that comes with a preview (`SharePreview` of
// SwiftUI): its title, and its image or its icon on the card beside it. The sheet stands over the
// screen while the application's state says that it is open.
import { overlay } from "./overlays.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const FILLING = [["width", "100%"], ["height", "100%"]];

/** The width of a picture in points, as the application's fact names it. */
const widthOf = ({ arguments: given = {} }) => (given.size ?? Object.values(given).find(isNode)?.arguments?.size)?.width;

/** `card`: a picture on the card of the sheet. It fills the card; one that is narrower than
 * `below` stands in its center with a size of its own. */
export function card(found, picture, { rule: { card: { below = 0, declares } } }) {
  if (!isNode(picture)) return false;
  const width = below ? widthOf(picture) : Infinity;
  if (typeof width !== "number") return false;
  const size = width < below ? declares : FILLING;
  found.slots.image = [{ ...picture, declares: [...(picture.declares ?? []), ...size, ["replacedContentFit", "cover"]] }];
}

/** `sharePreview`: the sheet with this preview. Without a picture the card shows the icon of the
 * application, which the preview does not have. */
export function sharePreview(found, value, { platform, read }) {
  if (!isNode(value)) return false;
  const { slots, unresolved, rest } = read({ ...value, platform });
  if (!slots.image || unresolved.length || Object.keys(rest).length) return false;
  found.children.push(overlay("bottom", [{ control: { kind: "share-sheet" }, slots, content: [] }]));
}
