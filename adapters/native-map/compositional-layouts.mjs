// A collection view with a compositional layout, as views that stand at the frames of the layout.
// The application gives the views on show: the items in the order of their sections (`subviews`),
// how many each section has (`numberOfItems`, all in one unless written), and the headers, footers
// and badges with their kind and place (`supplementaryViews`).
import { framesOf } from "./compositional-frames.mjs";
import { Missing } from "./missing-fact.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** A view at its frame, which it fills. Views with a higher index stand over the others. */
function placed(view, { x, y, width, height }, z = 0) {
  const place = [["position", "absolute"], ["left", x], ["top", y], ["width", width], ["height", height], ...(z ? [["zIndex", z]] : [])];
  return { ...view, declares: [...(view.declares ?? []), ...place] };
}

/** The header or badge of a kind, for a section and an item in it. */
function extraOf(extras, kind, section, item = 0) {
  const found = extras.find(({ elementKind, indexPath: [ofSection = 0, ofItem = 0] = [] }) => lastName(elementKind) === lastName(kind) && ofSection === section && ofItem === item);
  if (!isNode(found?.view)) throw new Missing(`The view of the kind ${kind} for section ${section} is not given`);
  return found.view;
}

/** Whether the source shows how the layout is made. Otherwise its views are in the order given. */
const isKnown = ({ arguments: { section, sectionProvider } = {} }) => [section, ...(Array.isArray(sectionProvider) ? sectionProvider : [])].some((one) => isNode(one?.arguments?.group));

/** The views of the layout at their places, or an error with what is missing. */
export function compositional(layout, items, { width, height, numberOfItems = [items.length], supplementaryViews: extras = [] }) {
  if (!isKnown(layout) || items.some((item) => item.arguments?.frame)) return;
  if (![width, height].every((side) => side > 0)) throw new Missing("The frames of the layout follow from the size of the collection view, which its `frame` gives");
  if (numberOfItems.reduce((sum, count) => sum + count, 0) !== items.length) throw new Missing("The sections do not have as many items as the collection view has views");
  const { sections, headers } = framesOf(layout, numberOfItems, { width, height });
  let next = 0;
  const views = sections.flatMap(({ items: frames, headers: own }, section) => [
    ...frames.flatMap(({ frame, z, badges }, item) => [placed(items[next++], frame, z), ...badges.map((badge) => placed(extraOf(extras, badge.kind, section, item), badge.frame, badge.z))]),
    ...own.map((one, item) => placed(extraOf(extras, one.kind, section, own.slice(0, item).filter(({ kind }) => kind === one.kind).length), one.frame, one.z)),
  ]);
  return [...views, ...headers.map((one) => placed(extraOf(extras, one.kind, 0), one.frame, one.z))];
}
