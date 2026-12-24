// The views that an Android content transition moves, and the transitions of a set that take each
// of them. The facts are those of the framework's public source:
// ViewGroup.captureTransitioningViews and isTransitionGroup, Transition.isValidTarget and
// TransitionInflater.getTargetIds, https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/
import { gap } from "./motion-table.mjs";

/** The name of an id without its package and prefix: `@+id/title`, `@id/title` and `title` are one. */
const idName = (id) => (typeof id === "string" ? id.replace(/^@\+?(android:)?id\//, "") : id);

/** Whether a group of views moves as one: its own `transitionGroup`, else a background, a
 * transition name, or an outline other than the one of its background. */
function isGroup(node) {
  if (typeof node.transitionGroup === "boolean") return node.transitionGroup;
  return Boolean(node.background) || node.transitionName !== undefined || (node.outline !== undefined && node.outline !== "background");
}

/** The part of a box that its parents and the scene root leave on screen. */
function within([x, y, width, height], [left, top, right, bottom]) {
  return [Math.max(x, left), Math.max(y, top), Math.min(x + width, right), Math.min(y + height, bottom)];
}

/** The views that move, each with its `path` of child places from the root: a visible view, or a
 * group that moves as one; the children of another group are looked at in its place. A view that
 * the screen does not show is taken away (stripOffscreenViews), and so is a shared element. */
export function transitioningViews(views, root) {
  const found = [];
  const visit = (node, path, shown) => {
    if (node.visible === false) return;
    const box = node.box ?? gap("The transition reads the box of each view", path.join("/"));
    const left = within(box, shown);
    if (Array.isArray(node.children) && !isGroup(node)) {
      node.children.forEach((child, place) => visit(child, [...path, place], left));
      return;
    }
    if (left[0] < left[2] && left[1] < left[3] && !node.shared) found.push({ ...node, path });
  };
  const [x, y, width, height] = root;
  views.forEach((node, place) => visit(node, [place], [x, y, x + width, y + height]));
  return found;
}

/** The attributes of a `<target>` in the order TransitionInflater reads them, with the list each fills. */
const TARGETS = [["targetId", "ids"], ["excludeId", "excludeIds"], ["targetName", "names"], ["excludeName", "excludeNames"], ["excludeClass", "excludeClasses"], ["targetClass", "classes"]];

/** The targets of a transition element: its `<targets>` children, each `<target>` adding or
 * excluding by the first attribute that TransitionInflater reads. */
export function targetsOf({ children = [] }) {
  const targets = { ids: [], names: [], classes: [], excludeIds: [], excludeNames: [], excludeClasses: [] };
  for (const { type, children: inner = [] } of children) {
    if (type !== "targets") continue;
    for (const { arguments: given = {} } of inner) {
      const [name, list] = TARGETS.find(([attribute]) => given[attribute] !== undefined) ?? [];
      if (list) targets[list].push(name.endsWith("Id") ? idName(given[name]) : given[name]);
    }
  }
  return targets;
}

/** Whether a transition with `targets` takes a view (Transition.isValidTarget): exclusions first,
 * then any view where it names none, else one of its ids, transition names or classes. */
export function isTarget(targets, view) {
  const classes = view.classes ?? (view.class ? [view.class] : []);
  const id = idName(view.id);
  if (targets.excludeIds.includes(id) || targets.excludeClasses.some((name) => classes.includes(name))) return false;
  if (view.transitionName !== undefined && targets.excludeNames.includes(view.transitionName)) return false;
  if (!targets.ids.length && !targets.names.length && !targets.classes.length) return true;
  if (targets.classes.length && !view.classes && !view.class) gap("A transition that takes views by class reads the classes of each view", view.path?.join("/"));
  return targets.ids.includes(id) || targets.names.includes(view.transitionName) || targets.classes.some((name) => classes.includes(name));
}
