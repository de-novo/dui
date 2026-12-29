type Data = Record<string, any>;
// Elements whose laid-out box moves or resizes: shared elements of two screens, items that
// take another place, and containers that take the size of their new content.
import { argumentsOf, prepare, gap, isNode, motionTable, own, ruleOf } from "./motion-table.mts";
import { pathOf } from "./motion-outlines.mts";
import { changeTiming } from "./motion-timing.mts";
import { pointOf } from "./motion-solvers.mts";
import { overlayCut, raised } from "./motion-geometry.mts";

/** The timing and the box change along the way that the spec or the change itself names. A
 * box that only changes its size stays where it is. */
export function bent(
  platform: string,
  geometry: any,
  { timing, path: along }: Data,
  named: any,
  options: any,
) {
  const path = geometry.changes === "size" ? undefined : pathOf(platform, named ?? along, options);
  return { timing, geometry: path ? { ...geometry, path } : geometry };
}

/** What changes of a box, and what of its layout has the final state at once: on Android a view
 * and those around it are laid out once, and then only the edges of the view move. */
export const changedBox = (platform: string, changes: any) => ({
  changes,
  ...(changes === "position" ? {} : motionTable(platform).boxes),
});

/** The way of the first argument that names one. */
const wayOf = ({ path = [] }: Data, values: Data) =>
  [path]
    .flat()
    .map((name: string) => values[name])
    .find((way: any) => way !== undefined && way !== null);

/** The box change of a rule with a `timing`, `changes` and maybe an `anchor`. `carrier` is the
 * node whose own moves take the box along. */
export function boxChange(
  platform: string,
  rule: Data,
  values: Data,
  spec: any,
  { rtl, matched, carrier, backwards = false, ...options }: Data = {},
) {
  const named = String(values[rule.changes] ?? rule.changes).replace(/^.*\./, "");
  const changes = rule.names
    ? (own(rule.names, named) ?? gap("The part of the box that moves is not known", named))
    : named;
  const geometry = { ...changedBox(platform, changes), ...(matched ? { matched } : {}) };
  // A shared element of both kinds moves as one box, whatever point of it is the anchor.
  if (rule.anchor && !matched) {
    const [x, y] = pointOf(values[rule.anchor] ?? rule.anchor, rtl);
    geometry.anchor = { x, y };
  }
  // A parent that takes the box along at once, as a scroller does, is not animated.
  if (carrier && rule.carried && values[rule.carried] !== true) geometry.movesWith = carrier;
  if (rule.clip === true || values[rule.clip] === true) geometry.clip = true;
  return {
    trigger: { kind: "change" },
    ...bent(
      platform,
      geometry,
      changeTiming(platform, spec, backwards),
      wayOf(rule, values),
      options,
    ),
  };
}

const nameOf = (value: any) => String(value).replace(/^.*\./, "");

/** How the content of a shared element takes the size of its box, and whether the place it
 * leaves keeps its final size. */
function fitting(platform: string, rule: Data, values: Data, { changes }: Data, rtl: any) {
  const keepsPlace =
    rule.keepsPlace ??
    own(rule.keeps ?? {}, nameOf(values[rule.place])) ??
    (rule.place && gap("The size of the place of a shared element is not known"));
  // A box that only moves has its final size in any case.
  const kept = keepsPlace && changes !== "position" ? { keepsPlace } : {};
  if (!rule.resize) return kept;
  const mode = values[rule.resize];
  const resize =
    ruleOf(platform, "resizes", nameOf(isNode(mode) ? mode.type : mode)) ??
    gap("How the content takes the size of its box is not known");
  if (!resize.fit) return kept;
  const given = argumentsOf(resize, mode.arguments);
  const named = nameOf(given[resize.fit]);
  const point = given[resize.at];
  return prepare("sharedFit", {
    rule: resize,
    name: named,
    point: typeof point === "object" ? point : String(point),
    rtl: !!rtl,
    ...kept,
  });
}

/** Whether the element is drawn above the screen while it moves. */
const isAbove = ({ overlay }: Data, values: Data) => overlay === true || values[overlay] === true;

/** Whether the element is shared now. The key of `rememberSharedContentState` pairs it with
 * `matched`; its config is on unless a config of the application turns it off, which the fact
 * gives as `enabled`. */
export function isShared(platform: string, { type, arguments: given = {}, enabled }: Data) {
  const rule = ruleOf(platform, "shared", type);
  if (enabled !== undefined) return enabled === true;
  const config = rule?.enabledBy && given[rule.enabledBy.state]?.arguments?.[rule.enabledBy.config];
  if (config === undefined || config === null) return true;
  const name = typeof config === "string" ? config : config.type;
  if (
    rule.enabledBy.fixed.some((fixed: any) => name === fixed || String(name).endsWith("." + fixed))
  )
    return true;
  return gap("sharedEnabled", name);
}

/** An element that comes from the box of `matched`, the node with its key on the screen
 * before. `cutBy` is the nearest shared element around it that has a cut of its own. Its anchor matters only when one side of the box alone is shared. */
export function sharedElement(
  { platform, type, arguments: given, matched, cutBy, spec, backwards }: Data,
  rtl: any,
  filled: any,
  options: any,
) {
  const rule =
    ruleOf(platform, "shared", type) ?? gap("The shared element has no motion rule", type);
  if (!matched) gap("The element with the same key on the other screen is not known");
  const values = { ...argumentsOf(rule, given), $spec: spec };
  if (
    rule.anchor &&
    String(values[rule.changes]).endsWith("position") &&
    pointOf(values[rule.anchor], rtl).some((share: number) => share !== 0.5)
  )
    gap("The model matches positions by the centre only");
  const timing = filled(
    typeof rule.timing === "string" ? "$" + rule.timing.replace(/^\$/, "") : rule.timing,
    { ...values, spec },
  );
  const change = boxChange(platform, rule, values, timing, { ...options, rtl, matched, backwards });
  const above = isAbove(rule, values);
  const cut = above && rule.cut ? overlayCut(values[rule.cut], rtl, cutBy) : {};
  const geometry = {
    ...change.geometry,
    ...fitting(platform, rule, values, change.geometry, rtl),
    ...cut,
  };
  return {
    values,
    rule,
    change: { ...change, geometry },
    above: above ? [raised(change.timing, values[rule.order])] : [],
  };
}

/** An element that has its final place or size as long as the shared elements around it move by
 * `spec`. */
export function heldMotion(platform: string, rule: Data, given: any, { spec }: Data) {
  argumentsOf(rule, given);
  const { fill: _, ...timing } = changeTiming(platform, spec ?? rule.during).timing;
  return [{ trigger: { kind: "change" }, timing, geometry: { changes: rule.holds, holds: true } }];
}

/** An element that stays in place, above the shared elements, as long as they move by `spec`. */
export function raisedMotion(platform: string, rule: Data, given: any, { spec }: Data) {
  const values = argumentsOf(rule, given);
  return [raised(changeTiming(platform, spec ?? rule.raises).timing, values[rule.order])];
}
