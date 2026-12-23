// The explicit tab stops of a paragraph, as the model's `tabStops` list: an alignment and a
// distance from the start of the line for each.
//
// - Apple: `NSParagraphStyle.tabStops`, "The default value is an array of 12 left-aligned tabs
//   at 28-point intervals", with `addTabStop(_:)` and `removeTabStop(_:)` on a mutable style.
//   A tab is an `NSTextTab(textAlignment:location:options:)`, whose location is measured from
//   the leading margin; a `columnTerminators` option of one decimal separator aligns on it.
// - Pango: `PangoTabArray`, whose positions count pixels or Pango units, 1024 to a pixel.
import { hasOnly } from "./native-shapes.mjs";
import { typed } from "./value-types.mjs";

const PANGO_SCALE = 1024;
const DEFAULT_COUNT = 12;
const DEFAULT_STEP = 28;
const MOST = 64;

// A left or right stop names a side of the page; the model names a side of the line.
const SIDES = {
  natural: () => "start",
  justified: () => "start",
  center: () => "center",
  decimal: () => "decimal",
  left: (direction) => ({ ltr: "start", rtl: "end" })[direction],
  right: (direction) => ({ ltr: "end", rtl: "start" })[direction],
};

const short = (n) => Number(n.toFixed(4));

/** The record of one `NSTextTab`, for the native value table. */
export function textTab({ textAlignment, alignment = textAlignment, location, options }) {
  const names = options?.value ? Object.keys(options.value) : [];
  let side = alignment?.value;
  if (names.length) {
    const ends = options.value.columnTerminators?.value ?? options.value.columnTerminators;
    if (names.length > 1 || ends !== ".") return;
    side = "decimal";
  }
  if (!Object.hasOwn(SIDES, side ?? "") || location?.unit !== "dp") return;
  return typed("textTab", { alignment: side, position: location.value });
}

function stop(tab, direction) {
  if (!hasOnly(tab, ["alignment", "position"]) || !Number.isFinite(tab.position)) return;
  if (!Object.hasOwn(SIDES, tab.alignment ?? "") || tab.position < 0) return;
  const alignment = SIDES[tab.alignment](direction);
  return alignment && { alignment, position: short(tab.position) };
}

const defaults = () =>
  Array.from({ length: DEFAULT_COUNT }, (_, k) => ({
    alignment: "start",
    position: DEFAULT_STEP * (k + 1),
  }));

const EDITS = {
  list: (_, value, direction) =>
    Array.isArray(value) ? value.map((tab) => stop(tab, direction)) : undefined,
  add: (stops, value, direction) => [...stops, stop(value, direction)],
  remove: (stops, value, direction) => {
    const gone = stop(value, direction);
    if (!gone) return;
    return stops.filter((s) => s.position !== gone.position || s.alignment !== gone.alignment);
  },
  pango: (_, value, direction) => {
    if (value === null) return [];
    if (!hasOnly(value, ["positionsInPixels", "tabs"]) || !Array.isArray(value.tabs)) return;
    if (typeof value.positionsInPixels !== "boolean") return;
    const scale = value.positionsInPixels ? 1 : PANGO_SCALE;
    return value.tabs.map(({ alignment, location }) =>
      stop({ alignment, position: location / scale }, direction),
    );
  },
};

/** The stops after every assignment, addition and removal in order. */
export function tabStopSet(entries) {
  let stops = defaults();
  for (const { fact, rule } of entries) {
    if (fact.unit !== undefined) return;
    stops = EDITS[rule.part](stops, fact.value, fact.direction);
    if (!stops || stops.includes(undefined)) return;
  }
  stops = stops.toSorted((a, b) => a.position - b.position);
  if (stops.length > MOST || stops.some((s, k) => k && s.position === stops[k - 1].position)) return;
  const value = stops.map((s) => s.alignment + " " + s.position + "px").join(", ") || "none";
  return [{ property: "tabStops", value: { kind: "keyword", value } }];
}
