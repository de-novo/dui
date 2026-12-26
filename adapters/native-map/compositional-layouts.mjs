// A collection view with a compositional layout, as views that stand at the frames of the layout.
// The application gives the views on show: the items in the order of their sections (`subviews`),
// how many each section has (`numberOfItems`, all in one unless written), and the headers, footers
// and badges with their kind and place (`supplementaryViews`).
import { collectionViews } from "./compositional-frames.mjs";
import { Missing } from "./missing-fact.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The header or badge of a kind, for a section and an item in it. */
function extraOf(extras, kind, section, item = 0) {
  const found = extras.find(({ elementKind, indexPath: [ofSection = 0, ofItem = 0] = [] }) => lastName(elementKind) === lastName(kind) && ofSection === section && ofItem === item);
  if (!isNode(found?.view)) throw new Missing(`The view of the kind ${kind} for section ${section} is not given`);
  return found.view;
}

export function compositional(layout, items, { width, height, numberOfItems = [items.length], supplementaryViews: extras = [] }) {
  const order = collectionViews(layout, numberOfItems, { width, height }, items);
  let next = 0;
  return order?.map(({ kind, section, item, declares }) => {
    const view = section === undefined ? items[next++] : extraOf(extras, kind, section, item);
    return { ...view, declares: [...(view.declares ?? []), ...declares] };
  });
}
