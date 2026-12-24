// A shared element of an Android navigation (source model §9): the element of the window or
// fragment that comes takes the box of the element with its transition name on the other one, and
// the shared element transition of its side moves it to its own box. The platform's `move` is
// ChangeBounds, ChangeTransform, ChangeClipBounds and ChangeImageTransform; the last three change
// only what differs between the two elements. The facts are those of the framework's public
// source: Window (the defaults), EnterTransitionCoordinator, ExitTransitionCoordinator and
// FragmentTransition, https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/
import { inherited, itemsOf, resourceOf } from "./motion-window-transitions.mjs";
import { isTarget } from "./motion-transition-views.mjs";
import { gap, own } from "./motion-table.mjs";

/** A side without its own shared element transition takes that of the other way. */
const DEFAULTS = { windowSharedElementReturnTransition: "windowSharedElementEnterTransition", windowSharedElementReenterTransition: "windowSharedElementExitTransition", fragmentSharedElementReturnTransition: "fragmentSharedElementEnterTransition" };

/** The sides whose transition moves the element; on the others the element hands its box over and
 * keeps it. On the return side the adapter gives the fact to the element of the window that comes
 * back, whose `matched` is the element that goes. */
const MOVES = ["windowSharedElementEnterTransition", "windowSharedElementReturnTransition", "fragmentSharedElementEnterTransition", "fragmentSharedElementReturnTransition"];
const HANDS = ["windowSharedElementExitTransition", "windowSharedElementReenterTransition"];

/** The transitions that change one more thing of a shared element, and that thing. */
const CHANGES = { changeTransform: "transform", changeClipBounds: "clip", changeImageTransform: "imageMatrix" };
const VISIBILITY = ["fade", "slide", "explode"];
const PATHS = ["arcMotion", "patternPathMotion", "pathMotion"];

/** The ChangeBounds of a transition that take the element, each with its start delay. */
function boundsOf(node, fact, delay = 0) {
  if (!isTarget(node.targets, fact.view ?? {})) return [];
  const wait = delay + Math.max(node.arguments.startDelay ?? 0, 0);
  if (node.type === "transitionSet") {
    const found = node.children.map((child) => boundsOf(child, fact, wait));
    if (node.arguments.transitionOrdering === "sequential" && found.filter((one) => one.length).length > 1) gap("A sequential set with more than one transition of the shared element is not read");
    return found.flat();
  }
  if (node.type === "changeBounds") {
    if (node.children.some(({ type }) => PATHS.includes(type))) gap("A shared element along a path motion is not read");
    return [{ duration: node.duration, startDelay: wait, interpolator: node.interpolator }];
  }
  if (own(CHANGES, node.type)) return (fact.differs ?? []).includes(CHANGES[node.type]) ? gap("The shared elements differ in what this transition changes", `${node.type}: ${CHANGES[node.type]}`) : [];
  if (VISIBILITY.includes(node.type)) return [];
  return gap(node.type === "transition" ? "A transition of its own class is code that the resource names" : "The transition is not known", node.class ?? node.type);
}

/** The movement of the element for a shared element side; `shared` converts the box change. */
export function sharedTransitionMotion(fact, { shared }) {
  const { attribute } = fact;
  if (!MOVES.includes(attribute) && !HANDS.includes(attribute)) gap("The attribute is not one of a side of a navigation", attribute);
  const items = itemsOf(fact);
  const isFragment = attribute.startsWith("fragment");
  if (HANDS.includes(attribute) || (!isFragment && own(items, "windowActivityTransitions") !== true)) return [];
  const resource = resourceOf(fact, items, attribute, DEFAULTS);
  if (!resource) return [];
  const moves = boundsOf(inherited(resource), fact);
  if (moves.length > 1) gap("More than one ChangeBounds takes the shared element");
  if (!moves.length) return [];
  const [{ duration, startDelay, interpolator }] = moves;
  // A fragment's shared element moves in its place; a window's in the overlay of the window, unless
  // `windowSharedElementsUseOverlay` is false.
  const overlay = !isFragment && own(items, "windowSharedElementsUseOverlay") !== false;
  const given = { startDelay, windowSharedElementsUseOverlay: overlay, ...(duration === undefined ? {} : { duration }), ...(interpolator ? { interpolator } : {}) };
  return shared({ platform: fact.platform, from: fact.from, motion: "shared", type: "move", arguments: given, matched: fact.matched ?? gap("The element with the same transition name on the other screen is a fact of the navigation") });
}
