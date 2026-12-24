// A window that a navigation brings or takes away on Android (source model §9): the theme of
// the window names its window animation style (`windowAnimationStyle`), the style names an
// animation resource for each attribute, such as `activityOpenEnterAnimation`, and the system
// runs that resource on the window, whose parent is the screen. The styles and resources of the
// platform are in rules/input/android-windows.v1.json; the adapter gives those of the
// application as `styles` and `resources`, the attribute that the navigation reads, and the
// `window` and `screen` sizes. Measured with scripts/platforms/android-host (WindowTakes).
import { readFileSync } from "node:fs";
import { complexOf } from "./android-complex.mjs";
import { gap, isRecord, own } from "./motion-table.mjs";

const WINDOWS = JSON.parse(readFileSync(new URL("../../rules/input/android-windows.v1.json", import.meta.url), "utf8"));

/** How a window stands among the others while it moves (Animation.getZAdjustment). */
const STACKING = { normal: undefined, top: 1, bottom: -1 };

/** A task that starts behind the current one: the system runs the source animation on the window
 * that shows and the target animation on the one that goes (TRANSIT_OLD_TASK_OPEN_BEHIND in
 * AppTransition.java). A window that is shown or hidden again runs `windowShowAnimation` or
 * `windowHideAnimation`. */
const PHASES = { launchTaskBehindSourceAnimation: "enter", launchTaskBehindTargetAnimation: "exit", windowShowAnimation: "enter", windowHideAnimation: "exit" };

/** The arguments of a set that move no part of the window itself; the backdrop is the screen's
 * (motion-backdrops.mjs). */
const SET_ONLY = ["zAdjustment", "hasRoundedCorners", "detachWallpaper", "background", "showBackdrop", "backdropColor", "showWallpaper"];

/** A share of the parent is one of the window where the window fills the screen. */
function ofWindow(fact, given) {
  const fills = Array.isArray(fact.window) && Array.isArray(fact.screen) && fact.window[0] === fact.screen[0] && fact.window[1] === fact.screen[1];
  const shared = (value) => (typeof value === "string" && value.endsWith("%p") ? (fills ? value.slice(0, -1) : gap("A share of the screen is read only for a window that fills the screen", value)) : value);
  return Object.fromEntries(Object.entries(given).map(([name, value]) => [name, shared(value)]));
}

/** The resource without the share of its parent, as children of a set. */
function withinWindow(fact, resource) {
  const { children, arguments: given = {}, ...rest } = resource;
  return { ...rest, arguments: ofWindow(fact, given), ...(children ? { children: children.map((child) => withinWindow(fact, child)) } : {}) };
}

/** How long the resource runs: its longest child with its start offset (computeDurationHint);
 * a set gives its children its own duration. */
export function lengthOf({ arguments: given = {}, children }) {
  const childLength = (child) => (given.duration === undefined ? lengthOf(child) : (child.arguments?.startOffset ?? 0) + given.duration);
  return (given.startOffset ?? 0) + (children ? Math.max(0, ...children.map(childLength)) : (given.duration ?? 0));
}

/** What the set says of the window around its movement, held while it runs. */
function aroundTracks(fact, given) {
  const tracks = [];
  const stacking = own(STACKING, given.zAdjustment ?? "normal");
  if (stacking === undefined && given.zAdjustment !== undefined && given.zAdjustment !== "normal") gap("The stacking of the window is not known", given.zAdjustment);
  if (stacking) tracks.push({ property: "zIndex", keyframes: [0, 1].map((offset) => ({ offset, value: { kind: "number", value: stacking } })) });
  if (given.hasRoundedCorners) {
    const radius = fact.screenCornerRadius ?? gap("A window that moves has the corners of the screen, whose radius is a fact of the device");
    const corner = { x: { value: radius, unit: "dp" }, y: { value: radius, unit: "dp" } };
    const none = { value: 0, unit: "px" };
    const clip = { kind: "clipShape", clips: [{ shape: { inset: { top: none, right: none, bottom: none, left: none, round: { topLeft: corner, topRight: corner, bottomRight: corner, bottomLeft: corner } } } }] };
    tracks.push({ property: "clipShape", keyframes: [0, 1].map((offset) => ({ offset, value: clip })) });
  }
  return tracks;
}

/** How long an animator runs, with its start delay, once or with its repeats. */
export function animatorLength({ type, arguments: given = {}, children = [] }) {
  if (type === "set") return setStarts(given, children).reduce((most, { start, child }) => Math.max(most, start + animatorLength(child)), 0);
  if (given.repeatCount === -1) return gap("An animator that repeats without end has no end that the next one starts at");
  return (given.startOffset ?? 0) + (given.duration ?? 300) * ((given.repeatCount ?? 0) + 1);
}

/** When each child of an animator set starts: all at once, or one after the other (`ordering`). */
export function setStarts(given, children) {
  let start = 0;
  return children.map((child) => {
    const at = given.ordering === "sequentially" ? start : 0;
    start += given.ordering === "sequentially" ? animatorLength(child) : 0;
    return { start: at, child };
  });
}

/** A value of an animator resource: a number, or a dimension with its unit. */
function animatorValue(value, what) {
  if (typeof value === "number") return { value };
  const dimension = typeof value === "string" && value.match(/^(-?[\d.]+)(dp|dip|sp|px)$/);
  if (dimension) return { value: complexOf(Number(dimension[1])), unit: dimension[2] === "dip" ? "dp" : dimension[2] };
  return value === undefined ? gap("An animator without the value it starts from starts from the view's own, which the navigation does not give", what) : gap("The value of the animator is not known", value);
}

/** The animate facts of an animator resource, each starting when its set lets it. */
function animatorFacts(fact, resource, offset = 0) {
  const { type, arguments: given = {}, children = [] } = resource;
  if (type === "set") return setStarts(given, children).flatMap(({ start, child }) => animatorFacts(fact, child, offset + start));
  if (type !== "objectAnimator") return gap("The animator is not known", type);
  if (given.pathData !== undefined || given.propertyXName !== undefined) gap("An animator along a path of a navigation is not read");
  const [from, to] = [animatorValue(given.valueFrom, "valueFrom"), animatorValue(given.valueTo, "valueTo")];
  const times = Object.fromEntries(["duration", "interpolator", "repeatCount", "repeatMode"].filter((name) => given[name] !== undefined).map((name) => [name, given[name]]));
  const spec = { type: "objectAnimator", arguments: { ...times, startOffset: offset + (given.startOffset ?? 0) } };
  return [{ ...fact, motion: "animate", input: given.propertyName ?? gap("The animator names no property"), values: { from: from.value, to: to.value }, unit: from.unit ?? to.unit ?? "px", spec }];
}

/** Whether a resource holds animators rather than a view animation. */
export const isAnimator = ({ type, children = [] }) => type === "objectAnimator" || (type === "set" && children.some(isAnimator));

/** The window animation style of a popup (PopupWindow.computeAnimationResource): its own
 * `popupAnimationStyle`, none for `@empty`, and for the default one the drop-down styles of a
 * popup that drops down from its anchor, below or above it. */
function popupStyle({ popupAnimationStyle: style, isDropDown, aboveAnchor }) {
  if (style === "@empty" || style === "@null") return "@null";
  if (style !== undefined && style !== "@android:style/Animation.PopupWindow") return style.replace(/^@android:style\//, "");
  if (isDropDown === undefined) gap("Whether the popup drops down from its anchor is a fact of the application's call");
  return isDropDown ? (aboveAnchor ? "Animation.DropDownUp" : "Animation.DropDownDown") : "@null";
}

/** Whether the window of a navigation comes or goes, and the resource its style names for the
 * attribute; none where the style has none or `@null`, which shows the window at once. */
export function navigationResource(fact) {
  const attribute = fact.attribute ?? gap("The navigation names the attribute of the window animation style it reads");
  const phase = own(PHASES, attribute) ?? (attribute.endsWith("EnterAnimation") ? "enter" : attribute.endsWith("ExitAnimation") ? "exit" : gap("The attribute is not one of a window that comes or goes", attribute));
  const style = fact.popup ? popupStyle(fact) : (fact.windowAnimationStyle ?? gap("The theme of the window names its window animation style"));
  if (style === "@null") return { phase };
  const items = fact.styles?.[style] ?? own(WINDOWS.styles, style) ?? gap("The window animation style is a fact of the application", style);
  const name = own(items, attribute);
  if (name === undefined || name === "@null") return { phase };
  return { phase, resource: fact.resources?.[name] ?? own(WINDOWS.resources, name) ?? gap("The animation resource is a fact of the application", name) };
}

/** The movements of the window for a navigation: `effect` converts a view animation resource,
 * `animate` the animators of an animator resource (those of fragments). */
export function navigationMotion(fact, { effect, animate }) {
  const { phase, resource } = navigationResource(fact);
  if (!resource) return [];
  const trigger = { kind: "presence", phase };
  if (isAnimator(resource)) return animatorFacts(fact, resource).flatMap((inner) => animate(inner)).map((animation) => ({ ...animation, trigger }));
  const given = resource.arguments ?? {};
  const moving = withinWindow(fact, { ...resource, arguments: Object.fromEntries(Object.entries(given).filter(([key]) => !SET_ONLY.includes(key))) });
  const movements = effect({ ...fact, motion: "effect", ...moving, trigger, size: isRecord(fact.size) ? fact.size : undefined });
  const around = aroundTracks(fact, given);
  return around.length ? [...movements, { trigger, timing: { durationMs: lengthOf(resource) }, tracks: around }] : movements;
}
