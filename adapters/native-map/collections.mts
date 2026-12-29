// The frames that a compositional layout of AppKit or UIKit gives the items, headers and badges of
// a collection view of a known size: sections under each other, groups in a section, items in a
// group. Checked against the frames that NSCollectionView answers for the same layouts (macOS 26.5):
// - The last group of a section keeps the spaces that it has when it is full.
// - A header of a section stands outside its insets, and one that reaches over the start of the
//   section moves the items down.
// - Every frame ends on a pixel, and no badge shows that stands beside the content.
import { appearance } from "./appearance.mts";

type Fields = Record<string, any>;
const isNode = (value: any) =>
  !!value && typeof value === "object" && typeof value.type === "string";
import { call, project } from "./rust.mts";
import { Missing } from "./missing-fact.mts";

// An explicitly shared anchor has one offset. Object identity is lost on the wire.
function anchor(this: Fields, key: string, value: unknown) {
  if (key === "itemAnchor" && this.containerAnchor === value) return undefined;
  return value;
}

export function framesOf(layout: Fields, counts: unknown, view: Fields, scale = 2) {
  const result = call({ placement: "frames", value: { layout, counts, view, scale } }, anchor);
  if (result.error) throw new Missing(result.error);
  return project("frame_sources", result);
}

export function collectionViews(layout: Fields, counts: unknown, view: Fields, items: Fields[]) {
  const facts = project("frame_observations", counts, items);
  const result = call(
    { placement: "collectionViews", value: { layout, counts, view, ...facts } },
    anchor,
  );
  if (result?.error) throw new Missing(result.error);
  return result;
}

export function compositional(
  layout: Fields,
  items: Fields[],
  { width, height, numberOfItems = [items.length], supplementaryViews = [] }: Fields,
) {
  const order = collectionViews(layout, numberOfItems, { width, height }, items);
  if (!order) return;
  const views = project("ordered_views", order, items, supplementaryViews);
  if (views.error) throw new Missing(views.error);
  return views;
}
function place(found: Fields, layout: Fields, given: Fields) {
  const items: Fields[] = project("collection_items", found.children);
  const { frame } = given;
  const args = project("layout_args", layout);
  const out = appearance("collection", {
    type: layout.type,
    args,
    count: items.length,
    frame,
    framed: items.some((item) => item.arguments?.frame),
    background: isNode(given.backgroundView),
  });
  if (!out) return false;
  if (out.invalidInset) throw new TypeError("Cannot read properties of null (reading 'top')");

  const views = out.view
    ? compositional(layout, items, {
        ...out.view,
        numberOfItems: given.numberOfItems,
        supplementaryViews: given.supplementaryViews,
      })
    : undefined;
  project("apply_layout", found, out, views);
}
export const collectionActions = {
  ownSize(found: Fields, frame: Fields) {
    const style = appearance("collection", { own: true, frame });
    if (!style) return false;
    found.style.push(...style);
  },
  laidOut(found: Fields, layout: Fields, { given }: Fields) {
    if (!isNode(layout)) return false;
    return place(found, layout, given);
  },
  laidIn(found: Fields, columns: number, { rule, given }: Fields) {
    if (!project("collection_columns", columns)) return false;
    if (given[rule.laidIn]) return;
    return place(found, project("grid_layout", columns, given), given);
  },
};
export function grid(found: Fields, list: Fields[], { rule, given }: Fields) {
  const {
    numberOfColumns: columns = 1,
    cellSize: [width, height] = [],
    intercellSpacing: [across, down] = rule.apart,
  } = given;
  if (!Array.isArray(list) || !list.every(isNode) || !(columns > 0)) return false;
  const {
    selectedCell,
    selectedCells = [],
    mode,
    selectedRow: row,
    selectedColumn: column,
  } = given;
  const { when, color } = rule.backdrop ?? {};
  const cells = project("grid_observations", list, selectedCell, [...selectedCells]);
  const out = appearance("grid", {
    rule,
    cells,
    columns: +columns,
    row,
    column,
    width,
    height,
    across,
    down,
    mode,
    fill: given[rule.fills],
    draw: given[when],
    color: given[color],
  });
  project("cell_rows", found, list, out, +columns, height, across, down);
}
