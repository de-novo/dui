// The lines in which AppKit's own layout objects place the items of a collection view. The rules
// were measured on macOS: a grid layout shares the room of the view among its columns and rows,
// and a flow layout spreads as many items as fit over the width of the view.
import { compositional } from "./compositional-layouts.mjs";
import { appearance } from "./appearance.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

function place(found, layout, given) {
  const items = found.children.filter(isNode);
  const { frame } = given;
  const { minimumItemSize, maximumItemSize, estimatedItemSize, itemSize, scrollDirection,
    maximumNumberOfColumns, maximumNumberOfRows, minimumInteritemSpacing, minimumLineSpacing, margins, sectionInset } = layout.arguments ?? {};
  const args = { minimumItemSize, maximumItemSize, estimatedItemSize, itemSize, scrollDirection,
    maximumNumberOfColumns, maximumNumberOfRows, minimumInteritemSpacing, minimumLineSpacing, margins, sectionInset };
  const out = appearance("collection", {
    type: layout.type, args, count: items.length, frame,
    framed: items.some((item) => item.arguments?.frame), background: isNode(given.backgroundView),
  });
  if (!out) return false;
  if (out.invalidInset) throw new TypeError("Cannot read properties of null (reading 'top')");
  if (out.view) {
    const { numberOfItems, supplementaryViews } = given;
    const views = compositional(layout, items, { ...out.view, numberOfItems, supplementaryViews });
    if (!views) return;
    found.children = views;
    found.style.push(["position", "relative"]);
  } else if (out.style) {
    const style = out.style.map(([name, value]) => value.track
      ? [name, { kind: "tracks", tracks: Array.from({ length: value.count }, () => structuredClone(value.track)) }]
      : [name, value]);
    if (out.wrap) found.children = [{ type: "items", declares: [...style, ["height", "100%"]], children: found.children }];
    else found.style.push(...style);
  }
}

export const collectionActions = {
  ownSize(found, frame) {
    const style = appearance("collection", { own: true, frame });
    if (!style) return false;
    found.style.push(...style);
  },
  laidOut(found, layout, { given }) {
    if (!isNode(layout)) return false;
    return place(found, layout, given);
  },
  laidIn(found, columns, { rule, given }) {
    if (!Number.isInteger(columns) || columns < 0) return false;
    if (given[rule.laidIn]) return;
    const args = { maximumNumberOfColumns: columns, minimumItemSize: given.minItemSize, maximumItemSize: given.maxItemSize };
    return place(found, { type: "NSCollectionViewGridLayout", arguments: args }, given);
  },
};
