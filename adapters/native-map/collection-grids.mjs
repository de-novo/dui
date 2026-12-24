// The lines in which AppKit's own layout objects place the items of a collection view. The rules
// were measured on macOS: a grid layout shares the room of the view among its columns and rows,
// and a flow layout spreads as many items as fit over the width of the view.
import { compositional } from "./compositional-layouts.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const px = (value) => ({ value, unit: "px" });

/** Width and height of a size, written as `[60, 40]` or `{width, height}`. */
function sizeOf(size) {
  const [width = 0, height = 0] = Array.isArray(size) ? size : [size?.width, size?.height];
  return [width, height].every(Number.isFinite) ? { width, height } : undefined;
}

/** A column or a row: never below the least size, and a share of the room up to the largest one. */
const line = (least, most) => ({ min: px(least), max: most > 0 ? px(most) : { fr: 1 } });
const lines = (count, size) => ({ kind: "tracks", tracks: Array.from({ length: count }, () => structuredClone(size)) });

/** The space between the items and around them. */
function spaces({ minimumInteritemSpacing: across, minimumLineSpacing: down }, { top = 0, left = 0, bottom = 0, right = 0 } = {}, usual = 0) {
  const sides = Object.entries({ paddingTop: top, paddingLeft: left, paddingBottom: bottom, paddingRight: right });
  return [["columnGap", px(across ?? usual)], ["rowGap", px(down ?? usual)], ...sides.map(([side, size]) => [side, px(size)])]
    .filter(([, { value }]) => value)
    .map(([property, size]) => [property, { kind: "length", ...size }]);
}

/** The items share the view: `maximumNumberOfColumns` across, unless there are fewer. */
function shared(layout, items) {
  const { maximumNumberOfColumns: most = 0, maximumNumberOfRows: rows = 0 } = layout;
  const [least, largest] = [sizeOf(layout.minimumItemSize), sizeOf(layout.maximumItemSize)];
  // Without a number of columns, a least size asks how many of them fit into the view.
  if (!least || !largest || (!most && least.width)) return;
  const columns = Math.min(most || items, items);
  const down = Math.min(rows || Infinity, Math.ceil(items / columns));
  return [
    ["display", "grid"],
    ["gridTemplateColumns", lines(columns, line(least.width, largest.width))],
    ["gridTemplateRows", lines(down, line(least.height, largest.height))],
    ...spaces(layout, layout.margins),
  ];
}

/** Items of one size in as many columns as the width of the view holds. The first and the last
 * one stand at the edges, and a column that is alone in the middle. */
function flowing(layout, items, view) {
  // An item answers with the estimated size unless its class has another, which its frame says.
  const estimate = sizeOf(layout.estimatedItemSize);
  const size = estimate?.width && estimate.height ? estimate : sizeOf(layout.itemSize);
  const { left = 0, right = 0 } = layout.sectionInset ?? {};
  // Down a view that scrolls across, its height decides.
  if (!size?.width || !view?.width || (lastName(layout.scrollDirection) ?? "vertical") !== "vertical") return;
  const { minimumInteritemSpacing: gap = 10 } = layout;
  const columns = Math.max(1, Math.floor((view.width - left - right + gap) / (size.width + gap)));
  return [
    ["display", "grid"],
    ["gridTemplateColumns", lines(columns, px(size.width))],
    ["gridAutoRows", lines(1, px(size.height))],
    ["justifyContent", columns > 1 ? "spaceBetween" : "center"],
    ["alignContent", "start"],
    ...spaces(layout, layout.sectionInset, 10),
  ];
}

const LAYOUTS = { NSCollectionViewGridLayout: shared, NSCollectionViewFlowLayout: flowing };

/** The lines of a view whose layout object is one of AppKit's own. Items that say their frame
 * themselves need no lines. `columns` is the number that the view itself asks for. */
function placeItems(found, layout, view) {
  const items = found.children.filter(isNode);
  if (!items.length) return false;
  if (lastName(layout.type) === "NSCollectionViewCompositionalLayout") {
    const views = compositional(layout, items, view);
    if (!views) return;
    found.children = views;
    found.style.push(["position", "relative"]);
    return;
  }
  const lay = LAYOUTS[lastName(layout.type)];
  if (!lay || items.some((item) => item.arguments?.frame)) return;
  const style = lay(layout.arguments ?? {}, items.length, view);
  // How many items fit is not said. Their places are those of the views.
  if (!style) return lay === shared ? false : undefined;
  // A view behind the items is no item.
  found.children = view.hasBackground ? [{ type: "items", declares: [...style, ["height", "100%"]], children: found.children }] : found.children;
  if (!view.hasBackground) found.style.push(...style);
}

export const collectionActions = {
  // The size that the application gives a view, as its `frame` has it.
  ownSize(found, frame) {
    const size = sizeOf(frame);
    if (!size?.width || !size.height) return false;
    found.style.push(["width", size.width], ["height", size.height]);
  },
  // The object that places the items of a collection view.
  laidOut(found, layout, { given }) {
    if (!isNode(layout)) return false;
    const { numberOfItems, supplementaryViews } = given;
    return placeItems(found, layout, { ...sizeOf(given.frame), hasBackground: isNode(given.backgroundView), numberOfItems, supplementaryViews });
  },
  // A view without such an object that says how many columns it has.
  laidIn(found, columns, { rule, given }) {
    if (!Number.isInteger(columns) || columns < 0) return false;
    if (given[rule.laidIn]) return;
    const layout = { type: "NSCollectionViewGridLayout", arguments: { maximumNumberOfColumns: columns, minimumItemSize: given.minItemSize, maximumItemSize: given.maxItemSize } };
    return placeItems(found, layout, { hasBackground: isNode(given.backgroundView) });
  },
};
