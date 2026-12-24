// A window that a navigation brings or takes away on Android (source model §9): the theme of
// the window names its window animation style (`windowAnimationStyle`), the style names an
// animation resource for each attribute, such as `activityOpenEnterAnimation`, and the system
// runs that resource on the window, whose parent is the screen. The styles and resources of the
// platform are in rules/input/android-windows.v1.json; the adapter gives those of the
// application as `styles` and `resources`, the attribute that the navigation reads, and the
// `window` and `screen` sizes. Measured with scripts/platforms/android-host (WindowTakes).
import { readFileSync } from "node:fs";
import { gap, isRecord, own } from "./motion-table.mjs";

const WINDOWS = JSON.parse(readFileSync(new URL("../../rules/input/android-windows.v1.json", import.meta.url), "utf8"));

/** How a window stands among the others while it moves (Animation.getZAdjustment). */
const STACKING = { normal: undefined, top: 1, bottom: -1 };

/** A task that starts behind the current one: the system runs the source animation on the window
 * that shows and the target animation on the one that goes (TRANSIT_OLD_TASK_OPEN_BEHIND in
 * AppTransition.java). A window that is shown or hidden again runs `windowShowAnimation` or
 * `windowHideAnimation`. */
const PHASES = { launchTaskBehindSourceAnimation: "enter", launchTaskBehindTargetAnimation: "exit", windowShowAnimation: "enter", windowHideAnimation: "exit" };

/** The arguments of a set that move no part of the window itself. */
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
function lengthOf({ arguments: given = {}, children }) {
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
  if (given.showBackdrop) gap("A backdrop behind the moving window is drawn by the system around the window");
  return tracks;
}

/** The movements of the window for a navigation: `effect` converts the resource. */
export function navigationMotion(fact, effect) {
  const attribute = fact.attribute ?? gap("The navigation names the attribute of the window animation style it reads");
  const phase = own(PHASES, attribute) ?? (attribute.endsWith("EnterAnimation") ? "enter" : attribute.endsWith("ExitAnimation") ? "exit" : gap("The attribute is not one of a window that comes or goes", attribute));
  const style = fact.windowAnimationStyle ?? gap("The theme of the window names its window animation style");
  if (style === "@null") return [];
  const items = fact.styles?.[style] ?? own(WINDOWS.styles, style) ?? gap("The window animation style is a fact of the application", style);
  const name = own(items, attribute);
  // A style without the attribute, or with @null, shows the window at once.
  if (name === undefined || name === "@null") return [];
  const resource = fact.resources?.[name] ?? own(WINDOWS.resources, name) ?? gap("The animation resource is a fact of the application", name);
  const given = resource.arguments ?? {};
  const moving = withinWindow(fact, { ...resource, arguments: Object.fromEntries(Object.entries(given).filter(([key]) => !SET_ONLY.includes(key))) });
  const trigger = { kind: "presence", phase };
  const movements = effect({ ...fact, motion: "effect", ...moving, trigger, size: isRecord(fact.size) ? fact.size : undefined });
  const around = aroundTracks(fact, given);
  return around.length ? [...movements, { trigger, timing: { durationMs: lengthOf(resource) }, tracks: around }] : movements;
}
