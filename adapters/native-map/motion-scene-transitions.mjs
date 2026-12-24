// A change of scene on Android (source model §9): the views of the scene root are replaced by
// those of another layout, and a transition runs over both: what goes fades out, what stays moves,
// and what comes fades in, by default. The transition is that of the transition manager for the
// two scenes (`<transition fromScene toScene transition>`), else the default AutoTransition. A
// window with `windowContentTransitions` changes scene each time its content is set, after the
// first. The facts are those of the framework's public source: TransitionManager.getTransition,
// Transition.matchStartAndEnd (matchOrder), Visibility.onAppear and onDisappear, ChangeBounds and
// PhoneWindow.setContentView, https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/
import { inherited, itemsOf, schedule, sceneOf } from "./motion-window-transitions.mjs";
import { gap, own } from "./motion-table.mjs";
import { readFileSync } from "node:fs";

const WINDOWS = JSON.parse(readFileSync(new URL("../../rules/input/android-windows.v1.json", import.meta.url), "utf8"));
const AUTO = { type: "autoTransition", arguments: {} };
/** The order in which a transition matches views of the two scenes (DEFAULT_MATCH_ORDER). An
 * instance never matches across two inflated layouts. */
const MATCHES = ["name", "instance", "id", "itemId"];

/** Every view of a scene with its path and the path of its parent, in the order it is drawn. */
function flatten(views, path = [], parent) {
  return views.flatMap((node, place) => {
    if (node.visible === false) return [];
    const at = [...path, place];
    return [{ ...node, path: at, parent }, ...flatten(node.children ?? [], at, at)];
  });
}

/** The views of the other scene with a key that only one view has (addViewValues). */
function uniquely(views, key) {
  const found = new Map();
  for (const view of views) if (view[key] !== undefined) found.set(view[key], found.has(view[key]) ? null : view);
  return found;
}

/** Pairs of views of the two scenes, matched by the transition's order. */
function matched(before, after, order) {
  const pairs = new Map();
  const left = new Set(before);
  for (const way of order) {
    if (!MATCHES.includes(way)) gap("The match order of the transition is not known", way);
    if (way === "itemId") {
      if (before.some(({ itemId }) => itemId !== undefined)) gap("Items of a list with stable ids are matched by the adapter's ids, which the list gives at run time");
      continue;
    }
    if (way === "instance") continue;
    const key = way === "name" ? "transitionName" : "id";
    const ends = uniquely(after.filter((view) => !pairs.has(view)), key);
    for (const [value, start] of uniquely([...left], key)) {
      const end = ends.get(value);
      if (start && end) {
        pairs.set(end, start);
        left.delete(start);
      }
    }
  }
  return pairs;
}

/** A box in the coordinates of its parent, as ChangeBounds compares them. */
const local = (view, views) => {
  const parent = view.parent && views.find(({ path }) => path.join("/") === view.parent.join("/"));
  return parent ? [view.box[0] - parent.box[0], view.box[1] - parent.box[1], view.box[2], view.box[3]] : view.box;
};

/** The views of the change with what each does: comes in (`enter`), goes (`exit`), moves, or
 * stays. A view that comes or goes with its parent does nothing of its own. */
function changeViews(fact, order) {
  const before = flatten(fact.before ?? gap("A change of scene reads the views of the scene before"));
  const after = flatten(fact.after ?? gap("A change of scene reads the views of the scene after"));
  const pairs = matched(before, after, order);
  const starts = new Set(pairs.values());
  const ends = [...pairs.keys()];
  const isParentNew = (view, views, kept) => view.parent && !kept.has(views.find(({ path }) => path.join("/") === view.parent.join("/")));
  const coming = after.filter((view) => !pairs.has(view) && !isParentNew(view, after, new Set(ends))).map((view) => ({ ...view, side: "after", phase: "enter" }));
  const going = before.filter((view) => !starts.has(view) && !isParentNew(view, before, starts)).map((view) => ({ ...view, side: "before", phase: "exit" }));
  const startOf = (path) => path && before.find((view) => view.path.join("/") === path.join("/"));
  const endOf = (start) => start && ends.find((view) => pairs.get(view) === start);
  const staying = ends.map((view) => {
    const start = pairs.get(view);
    const [from, to] = [local(start, before), local(view, after)];
    const parentMoves = start.box[0] - from[0] !== view.box[0] - to[0] || start.box[1] - from[1] !== view.box[1] - to[1];
    // The parents are the same where the old one is matched to the new one, or both are the root.
    const [old, now] = [startOf(start.parent), view.parent?.join("/")];
    const reparented = old ? endOf(old)?.path.join("/") !== now : now !== undefined;
    return { ...view, side: "after", parentMoves, reparented, ...(from.some((value, at) => value !== to[at]) ? { moved: true } : { stays: true }) };
  });
  return [...coming, ...going, ...staying];
}

/** The transition of the change: the manager's for the two scenes, else its for the scene that
 * comes, else AutoTransition (TransitionManager.getTransition). */
function transitionOf(fact) {
  const manager = fact.manager?.children ?? [];
  const entries = manager.filter(({ type }) => type === "transition").map(({ arguments: given = {} }) => given);
  const entry = entries.find((given) => given.toScene === fact.toScene && given.fromScene === fact.fromScene) ?? entries.find((given) => given.toScene === fact.toScene && given.fromScene === undefined);
  if (!entry) return AUTO;
  const name = entry.transition ?? gap("The transition manager names no transition for the scenes", fact.toScene);
  return fact.transitions?.[name] ?? own(WINDOWS.transitions, name) ?? gap("The transition resource is a fact of the application", name);
}

/** What one view of the change does: `{ phase, animators }` for one that comes or goes, or the
 * animator of its box for one that moves. */
function sceneAnimators(fact) {
  if (fact.window) {
    const items = itemsOf({ ...fact, attribute: "windowContentTransitions" });
    if (own(items, "windowContentTransitions") !== true || fact.first) return { animators: [] };
    if (items.windowContentTransitionManager) fact = { ...fact, manager: fact.managers?.[items.windowContentTransitionManager] ?? gap("The transition manager is a fact of the application", items.windowContentTransitionManager) };
  }
  const tree = inherited(transitionOf(fact));
  const order = tree.arguments.matchOrder ? tree.arguments.matchOrder.split(",").map((way) => way.trim()).filter(Boolean) : MATCHES;
  const views = changeViews(fact, order);
  const scene = sceneOf({ ...fact, attribute: "scene", root: fact.root ?? gap("A change of scene runs in its scene root, whose box is a fact of the layout") });
  const { animators } = schedule(tree, views, { scene, refreshRate: fact.refreshRate }, 0, 0);
  const [side, path] = fact.gone ? ["before", fact.gone] : ["after", fact.node ?? gap("The element's place in the scene is a fact of the layout")];
  const isMine = (view) => view.side === side && view.path.join("/") === path.join("/");
  return { animators: animators.filter(({ view }) => isMine(view)), view: views.find(isMine) };
}

const sameTiming = (one, other) => one.delay === other.delay && one.duration === other.duration && one.interpolator === other.interpolator;

/** How the box of a view that stays moves: ChangeBounds moves it by its place in its parent, and
 * where the parent changed and lies elsewhere, ChangeTransform moves it from where the old one put
 * it. Both at once move the box on the screen in a straight line. */
function moveOf(animators, view) {
  const bounds = animators.find((animator) => animator.bounds);
  const reparent = animators.find((animator) => animator.reparent);
  if (!view?.parentMoves) return bounds && { ...bounds, overlay: false };
  if (!view.reparented) return bounds && gap("ChangeBounds moves a view by its place in its parent, and the change of scene moves the parent too");
  if (reparent && (view.stays ? !bounds : bounds && sameTiming(bounds, reparent))) return reparent;
  return gap(reparent ? "ChangeBounds and ChangeTransform move the view with different timing" : "Without ChangeTransform's reparent the view of a new parent moves only by its place in it");
}

/** The box of the element from that of the matched view of the scene before. */
function movedBox(fact, move, shared) {
  const given = { startDelay: move.delay, windowSharedElementsUseOverlay: move.overlay, ...(move.duration === undefined ? {} : { duration: move.duration }), ...(move.interpolator ? { interpolator: move.interpolator } : {}) };
  return shared({ platform: fact.platform, from: fact.from, motion: "shared", type: "move", arguments: given, matched: fact.matched ?? gap("The view of the scene before that the change matches is a fact of the adapter's nodes") });
}

/** Whether a set or one of its children matches views in another order than the whole. */
function ordersOf(node) {
  return [node.arguments.matchOrder, ...(node.children ?? []).flatMap(ordersOf)].filter((order) => order !== undefined);
}

/** The animations of the element for a change of scene: `animate` converts a fade or a move of a
 * view that comes or goes, `shared` the box of one that stays and moves. */
export function sceneMotion(fact, { animate, shared }) {
  if (new Set(ordersOf(inherited(transitionOf(fact)))).size > 1) gap("Transitions of one set that match views in different orders are not read");
  const { animators, view } = sceneAnimators(fact);
  const move = moveOf(animators, view);
  return animators.filter((animator) => !animator.bounds && !animator.reparent).flatMap((animator) => {
    const trigger = { kind: "presence", phase: animator.view.phase };
    return animator.values().flatMap(({ input, values, unit }) => {
      const times = { duration: animator.duration, startOffset: animator.delay, ...(animator.interpolator ? { interpolator: animator.interpolator } : {}) };
      return animate({ platform: fact.platform, from: fact.from, motion: "animate", input, values, ...(unit ? { unit } : {}), spec: { type: "objectAnimator", arguments: times } });
    }).map((animation) => ({ ...animation, trigger, timing: { ...animation.timing, fill: "both" } }));
  }).concat(move ? movedBox(fact, move, shared) : []);
}
