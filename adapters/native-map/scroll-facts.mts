// A callback can reenter the converter, throw an arbitrary JS value or
// return a shared SDK object. Keep it live for the duration of this request.
import { Missing } from "./missing-fact.mts";
import { place, placed, display, measurement } from "./observations.mts";
import { project, call } from "./rust.mts";
import { selection } from "./android-host.mts";

type Fields = Record<string, any>;
const dp = { unit: "dp" };
const resolve = (viewport: string, value: unknown) => place({ viewport }, value);

function checked(out: any) {
  if (out?.failed) throw out.error;
  if (out?.missing) throw new Missing(out.missing);
  return out;
}
export function numberOf(value: unknown, name: string): number {
  return checked(project("viewport_number", value, name));
}
const weights = (given: (name: string) => unknown[] | null | undefined) =>
  given("flexWeights")?.map((value) => numberOf(value, "flexWeights"));
export function viewportItems(kind: string, input: Fields) {
  const result = checked(project("viewport_pages", kind, input, resolve));
  if (result.invalidLength) throw new RangeError("Invalid array length");
  return result;
}
const rule = (name: string) => (context: Fields) =>
  checked(project("viewport_action", name, context, resolve, viewportItems, dp, weights));
export const carouselRules = { carouselItems: rule("carouselItems") };
export const scrollRules = {
  scrollStart: rule("scrollStart"),
  zeroOffset: rule("zeroOffset"),
  pageEnds: rule("pageEnds"),
  fillRemaining: rule("fillRemaining"),
  shrinkingHeader: rule("shrinkingHeader"),
  clippedOverlap: rule("clippedOverlap"),
  collapsingBackground: rule("collapsingBackground"),
  restingBackground: rule("restingBackground"),
  middleTitle: rule("middleTitle"),
  shrinkingRow: rule("shrinkingRow"),
  columnsByWidth: rule("columnsByWidth"),
  crossOrder: rule("crossOrder"),
  sliverStack: rule("sliverStack"),
};
const selectCompose = (compose: string, value: unknown) => place({ compose }, value);
function page(value?: Fields) {
  const { pageSize, ...rest } = value ?? {};
  return { pageSize, rest };
}
const compose = (name: string) => (context: Fields) =>
  checked(project("compose_view", name, context, display, placed, selectCompose, page, null));
export const composeRules = {
  fitInside: compose("fitInside"),
  fitOutside: compose("fitOutside"),
  alignPlace: compose("alignPlace"),
  pages: compose("pages"),
  windowBlur: compose("windowBlur"),
  windowWidth: compose("windowWidth"),
  popupPlace: compose("popupPlace"),
  layoutResult: compose("layoutResult"),
  tabPlace: compose("tabPlace"),
  parallax: compose("parallax"),
  laterFacts: compose("laterFacts"),
};
const selectParent = (parent: string, value: unknown) => selection({ parent }, value);
const columns = (v: unknown) => (v == null || v === "*" ? v : String(v).split(",").map(Number));
const change = (kind: string, entries: unknown, values: unknown) => (fact: unknown) =>
  project("change_parent", kind, entries, values, fact);
const childrenOf = (children: unknown[], spec: unknown, facts: unknown) =>
  children.map((child, index) => checked(project("parent_child", child, index, spec, facts)));
const parentRule = (name: string) => (context: Fields) => {
  const result = checked(
    project("parent_view", name, context, selectParent, columns, change, dp, childrenOf),
  );
  if (result.invalidLength) throw new RangeError("Invalid array length");
  return result;
};
export const androidParentRules = {
  tableColumns: parentRule("tableColumns"),
  usualMargins: parentRule("usualMargins"),
  groupMargins: parentRule("groupMargins"),
  gridLines: parentRule("gridLines"),
  weightSum: parentRule("weightSum"),
  largestChild: parentRule("largestChild"),
  goneChildren: parentRule("goneChildren"),
  ignoredGravity: parentRule("ignoredGravity"),
  goneSibling: parentRule("goneSibling"),
};

// Native callbacks can retain identity, skip sparse rows and throw the
// original JS value. Only the fields requested by Rust are observed.
const host = {
  display,
  placed,
  measurement,
  resolve,
  absent: null,
  optional: (around: Fields, key: string) => around.ifGiven(key),
  clear: (by: unknown, edges: unknown) =>
    call({ preparation: "clear", value: { by, edges } }) ?? undefined,
  defaults: (kind: string, value: unknown) => selection({ default: kind }, value),
  channels: (value: unknown) => (Array.isArray(value) ? value.map(Number) : undefined),
  isMissing: (error: unknown) => error instanceof Missing,
  eachRow: (value: unknown[] | null, rule: Fields, like: unknown) =>
    (value ?? []).flatMap((row, index) => checked(project("measured_row", row, index, rule, like))),
  drop: (facts: unknown[], clear: boolean) => (fact: unknown) =>
    project("measured_drop", facts, clear, fact),
};
const measured = (name: string) => (context: Fields) =>
  checked(project("measured_view", name, context, host));
export const insetRules = {
  safeArea: measured("safeArea"),
  viewLimits: measured("viewLimits"),
  keyboard: measured("keyboard"),
};
export const pairRules = {
  clipMode: measured("clipMode"),
  textScale: measured("textScale"),
  imageCenter: measured("imageCenter"),
  decodedSize: measured("decodedSize"),
  boxInLine: measured("boxInLine"),
  lineOfFont: measured("lineOfFont"),
  eachRow: measured("eachRow"),
};
export const toolbarRules = { selectionToolbar: measured("selectionToolbar") };
export const composeDefaultRules = {
  chipPadding: measured("chipPadding"),
  searchBarWidth: measured("searchBarWidth"),
  touchSize: measured("touchSize"),
  indicatorLine: measured("indicatorLine"),
  focusLayer: measured("focusLayer"),
};
export const appleAnchorRules = {
  pointedRect: measured("pointedRect"),
  shrunkText: measured("shrunkText"),
  cornerOffset: measured("cornerOffset"),
  scaledCell: measured("scaledCell"),
};
