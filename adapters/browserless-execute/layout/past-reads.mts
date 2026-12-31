// Only this worker can query DOM wrappers and retain weak keys, live resize
// callbacks and snapshot payloads. Replay and retention run in the private
// Rust instance. Its ordinals remain stable across followed saves.
import { readFileSync } from "node:fs";
import { isElement } from "../host/node-type.mts";
import { hostObserver } from "../host/observers.mts";
import type { HostObserver } from "../host/observers.mts";
import { askForLayouts, liveResizeEnabled, measurementsPath } from "../host/options.mts";
import { xpath } from "../host/paths.mts";
import { window } from "../host/sandbox.mjs";
import {
  geometry,
  putUnits,
  readback as spec,
  readUnits,
  rectangles,
  rules,
} from "../worker-rules.mts";
import type {
  Box,
  Feedback,
  Found,
  LiveEvidence,
  LiveGeometry,
  Lookup,
  MeasurementSnapshot,
  Read,
  Sample,
  SettledLookup,
} from "./reads.d.mts";
export type { Box, Found, Lookup, MeasurementSnapshot, PriorWrite, Read } from "./reads.d.mts";

const op = spec.operations;
const numeric = (value: unknown) => (typeof value === "number" ? value : NaN);

function feedback(): Feedback {
  let input: Partial<Feedback> | undefined;
  if (measurementsPath) {
    try {
      input = JSON.parse(readFileSync(measurementsPath, "utf8"));
    } catch {
      // A missing or unreadable feedback file supplies no prior observations.
    }
  }
  // The execution that this page repeats could ask too, and the caller knows its answers.
  if (input?.asksForLayouts === true) askForLayouts();
  return {
    round: rules.dui_lookup_round(numeric(input?.round)),
    boxes: input?.boxes && typeof input.boxes === "object" ? input.boxes : {},
    lookups: Array.isArray(input?.lookups) ? input.lookups : [],
    readTime: input?.readTime,
    rectanglePaths: input?.rectanglePaths,
    compactFeedback: input?.compactFeedback === true,
    followRectangleReads: input?.followRectangleReads === true,
    movedMetrics: input?.movedMetrics,
    movedIntersections: input?.movedIntersections,
    probeTexts: input?.probeTexts,
    probePaths: input?.probePaths,
  };
}
export const layoutMeasurements = feedback();
// The worker owns the exact UTF-16 path strings. Names from feedback
// and retry requests have separate roles in the layout budget.
function bindPaths(kind: number, keys?: string[]) {
  const add = (key: string) => {
    putUnits(key);
    rules.dui_layout_track(kind);
  };
  for (const key of keys ?? []) {
    if (typeof key === "string") add(key);
  }
  return {
    add,
    has(key: string) {
      putUnits(key);
      return !!rules.dui_layout_tracked(kind);
    },
    get size() {
      return rules.dui_layout_count(kind);
    },
  };
}
const kind = rectangles.operations;
export const scheduledRectangles = bindPaths(kind.SCHEDULED, layoutMeasurements.rectanglePaths);
export const rectanglePaths = bindPaths(kind.LEARNED);
export const movedMetrics = bindPaths(kind.MOVED_METRIC, layoutMeasurements.movedMetrics);
export const movedIntersections = bindPaths(
  kind.MOVED_TARGET,
  layoutMeasurements.movedIntersections,
);

for (const prior of layoutMeasurements.lookups) {
  if (typeof prior?.xpath !== "string") continue;
  putUnits(prior.xpath);
  rules.dui_lookup_displaced(prior.xpath === prior.settledXpath);
}

export const boxLookups: (Lookup | null)[] = [];
export let boxLookupsAligned = true;
export let priorLookupIndex = 0;
export const reportedLookupCount = rules.dui_lookup_reported;
export const measurementReads: Sample[] = [];
export let measurementReadCount = 0;
export let measurementReadsTruncated = 0;
export const reportedReadCount = rules.dui_read_reported;
export const unresolvedMeasurementElements = new WeakMap<object, string[]>();
export let pendingResizes = 0;
export function notePendingResize() {
  pendingResizes = rules.dui_read_resize();
}
export const viewportScrollReads = { width: 0, height: 0, unknownWidth: 0, unknownHeight: 0 };
export function noteViewportScrollRead(tall: boolean, value: unknown) {
  const offset = rules.dui_read_viewport(tall, numeric(value));
  const reads = viewportScrollReads;
  [reads.width, reads.height, reads.unknownWidth, reads.unknownHeight] = new Uint32Array(
    rules.memory.buffer,
    offset,
    4,
  );
}
export let capturingReadTime = false;
export function setCapturingReadTime(capturing: boolean) {
  capturingReadTime = capturing;
}

// An unknown answer can alter a branch even when no mutation follows it.
// Ask for the live path only for the first occurrence.
export let lastNonFiniteRead: number | null = null;
export const nonFiniteLayoutAnswers: {
  count: number;
  apis: Record<string, number>;
  first: { api: string; xpath: string | null; readIndex: number } | null;
} = { count: 0, apis: {}, first: null };

export function noteNonFiniteLayoutAnswer(element: unknown, api: string, frame = false) {
  putUnits(api);
  const count = rules.dui_read_nonfinite(frame);
  const label = readUnits(rules.dui_read_label(), rules.dui_read_label_length());
  lastNonFiniteRead = rules.dui_read_last_unknown();
  nonFiniteLayoutAnswers.apis[label] = count;
  nonFiniteLayoutAnswers.count = rules.dui_read_unknown_total();
  if (rules.dui_read_first_unknown()) {
    let path = null;
    try {
      if (isElement(element)) path = xpath(element);
    } catch {
      // The page may throw from an ancestor or sibling getter.
    }
    nonFiniteLayoutAnswers.first = { api: label, xpath: path, readIndex: lastNonFiniteRead };
  }
}

export function unknownFrameAnswer<T>(element: unknown, api: string, answer: T) {
  noteNonFiniteLayoutAnswer(element, api, true);
  return answer;
}

export function finiteMeasurement(box?: Box | null) {
  return !!rules.dui_read_finite(
    numeric(box?.x),
    numeric(box?.y),
    numeric(box?.width),
    numeric(box?.height),
  );
}

export function roundedMeasurement(value: unknown) {
  const number = rules.dui_read_round(numeric(value));
  if (!Number.isNaN(number)) return number;
}

export function rectMeasurementAnswer(rect?: object) {
  let answer: Record<string, number> | undefined;
  for (const key of spec.rect) {
    const value = roundedMeasurement((rect as Record<string, unknown> | undefined)?.[key]);
    if (value !== undefined) (answer ??= {})[key] = value;
  }
  return answer;
}

type Repeat = { key: string; box: Box; api: string; read: number; revision: number; url: string };
let repeatedRects = new WeakMap<Element, Repeat>();
let pendingRepeat: Repeat | undefined;
let rectObserver: HostObserver | undefined;
let live: LiveGeometry;
export function bindReadbackGeometry(handles: LiveGeometry) {
  live = handles;
}
type Delivery = (element: Element, key: string) => Box | null | undefined;
let resizeCallbackBox: Delivery | undefined;
export function setResizeCallbackBox(measure?: Delivery) {
  resizeCallbackBox = measure;
}

function invalidate() {
  repeatedRects = new WeakMap();
  pendingRepeat = undefined;
}

function fresh(row?: Repeat) {
  return !!rules.dui_lookup_fresh(
    !row || row.revision === live.scrollStyleRevision,
    !row || row.url === window.location.href,
    live.hasElementScroll,
    !!live.viewportScroll.x,
    !!live.viewportScroll.y,
  );
}

export const nodeConnected = Object.getOwnPropertyDescriptor(
  window.Node.prototype,
  "isConnected",
)!.get!;
export const nodeDocument = Object.getOwnPropertyDescriptor(
  window.Node.prototype,
  "ownerDocument",
)!.get!;
export const nodeRoot = window.Node.prototype.getRootNode;

function disconnectedHtml(element: Element): true | undefined {
  if (!(element instanceof window.HTMLElement)) return;
  const connected = !!nodeConnected.call(element);
  const own = !connected && nodeDocument.call(element) === window.document;
  const shadow = own && nodeRoot.call(element) instanceof window.ShadowRoot;
  if (rules.dui_geometry_fragments(connected, own, shadow) === geometry.codes.EMPTY) return true;
}

export function measurementBoxFor(
  element: Element,
  allowSizeOnly = false,
  readApi?: string,
  registration?: number,
): Found & { lookupIndex: number } {
  const bounds = readApi === spec.bounding;
  const rects = readApi === spec.rects;
  const disconnected = readApi ? disconnectedHtml(element) : undefined;
  const key = xpath(element);
  const lookupIndex = rules.dui_lookup_next();
  const sampled = !!rules.dui_lookup_keep(lookupIndex);
  if (sampled) boxLookups[lookupIndex] = { element, xpath: key, registration, disconnected };
  const source = rules.dui_lookup_live(!!readApi, allowSizeOnly, !!resizeCallbackBox);
  if (source !== op.STORED) {
    boxLookupsAligned = false;
    if (disconnected) return { key, box: { hidden: true }, disconnected, lookupIndex };
    if (source === op.LIVE_LATER) return { key, box: null, lookupIndex };
    const box = live.currentRectangle(
      element,
      key,
      source === op.LIVE_SIZE ? "clientSize" : "rectangle",
    );
    if (sampled) boxLookups[lookupIndex]!.measuredAtRead = true;
    return { key, box, lookupIndex, flowRead: true, readTime: box ? true : undefined };
  }
  const prior = layoutMeasurements.lookups[priorLookupIndex];
  if (rectObserver?.takeRecords().length) invalidate();
  const current = !!pendingRepeat && fresh(pendingRepeat);
  pendingRepeat = undefined;
  putUnits(key);
  const candidate = rules.dui_lookup_prepare(current, bounds, rects, !!prior, sampled);
  const repeatable = candidate
    ? !!rules.dui_lookup_repeatable(
        element.isConnected,
        fresh(),
        layoutMeasurements.readTime?.index ?? -1,
      )
    : false;
  const route = rules.dui_lookup_route(
    prior?.xpath === key,
    prior?.disconnected === disconnected,
    liveResizeEnabled,
    prior?.registration === registration,
    repeatable,
  );
  priorLookupIndex = rules.dui_lookup_prior();
  let path: string | null;
  let refused: true | undefined;
  if (route & op.PRIOR) {
    path = typeof prior?.settledXpath === "string" ? prior.settledXpath : null;
  } else {
    if (route & op.CHECK_REPEAT) {
      const same = repeatedRects.get(element);
      if (
        same &&
        rules.dui_lookup_reuse(same.read, fresh(same), same.key === key, same.api === readApi)
      ) {
        pendingRepeat = same;
        return { key, box: same.box, lookupIndex, repeatOf: same.read };
      }
    }
    putUnits(key);
    const fallback = rules.dui_lookup_fallback(bounds, rects);
    boxLookupsAligned = !!rules.dui_lookup_aligned();
    rectObserver?.disconnect();
    rectObserver = undefined;
    path = fallback && element.isConnected ? key : null;
    if (!fallback) refused = true;
  }

  if (disconnected) return { key, box: { hidden: true }, disconnected, lookupIndex };
  const delivery = resizeCallbackBox;
  let box = delivery
    ? delivery(element, key)
    : path === null
      ? null
      : layoutMeasurements.boxes[path];
  const flow = rules.dui_lookup_flow(
    !!delivery,
    !!box?.scrollFlow,
    registration !== undefined,
    liveResizeEnabled,
  );
  if (flow === op.LIVE_FLOW) box = live.currentRectangle(element, key, "flow");
  const answer = rules.dui_lookup_answer(
    flow,
    !!box?.scrollFlow,
    !!delivery,
    box?.sizeOnly === true,
    !!box?.sizeOnly,
    finiteMeasurement(box),
    allowSizeOnly,
    bounds,
  );
  const found = { key, lookupIndex, box: answer & op.USE_BOX ? box : null };
  if (flow !== op.NO_FLOW) return { ...found, flowRead: true };
  if (delivery) return { ...found, deliveryTime: true };
  return {
    ...found,
    refused,
    rectSize: answer & op.USE_SIZE ? box?.rectSize : undefined,
    repeatable: !!(route & op.REMEMBER),
  };
}

function remember(element: Element, api: string, found: Found) {
  if (!found.repeatable) return;
  const { box, key } = found;
  putUnits(key);
  const keep = rules.dui_lookup_remember(
    !!found.repeatable,
    !!box,
    !!found.readTime,
    !!box?.sizeOnly,
    !!box?.hidden,
    !!box?.inline,
  );
  if (!keep || !box) return;
  if (!rectObserver) {
    rectObserver = hostObserver(window, invalidate);
    rectObserver.observe(window.document, {
      subtree: true,
      attributes: true,
      childList: true,
      characterData: true,
    });
  }
  repeatedRects.set(element, {
    key,
    box,
    api,
    read: measurementReadCount,
    revision: live.scrollStyleRevision,
    url: window.location.href,
  });
}

export function recordMeasurementRead(
  element: Element,
  api: string,
  found: Found,
  answer?: unknown,
) {
  measurementReadCount = rules.dui_read_count();
  remember(element, api, found);
  const prior = unresolvedMeasurementElements.get(element);
  const result = rules.dui_read_sample(
    measurementReads.length,
    false,
    !!found.box,
    !!found.probe,
    !!prior?.includes(api),
  );
  if (result & op.UNRESOLVED) {
    const names = prior ?? [];
    names.push(api);
    unresolvedMeasurementElements.set(element, names);
  }
  if (result & op.OMIT) {
    measurementReadsTruncated = rules.dui_read_truncated();
    return;
  }
  measurementReads.push({
    lookupIndex: found.lookupIndex,
    repeatOf: found.repeatOf,
    read: {
      api,
      pendingReason: found.pendingReason,
      deliveryTime: found.deliveryTime,
      readTime: found.readTime,
      xpath: found.key,
      status: spec.labels[result & op.STATUS],
      answer,
      metricUnavailable: found.metricUnavailable,
      // Tag the host sample itself. A nested app read or a full buffer
      // cannot let the tag escape to a different row.
      replayProbe: found.probe,
    },
  });
}

export function recordDeterministicMeasurement(element: Element, api: string, rect: object) {
  measurementReadCount = rules.dui_read_count();
  const result = rules.dui_read_sample(measurementReads.length, true, false, false, false);
  if (result & op.OMIT) {
    measurementReadsTruncated = rules.dui_read_truncated();
    return;
  }
  measurementReads.push({
    read: {
      api,
      xpath: xpath(element),
      status: spec.labels[result & op.STATUS],
      answer: rectMeasurementAnswer(rect),
    },
  });
}

export function settledBoxLookups() {
  const lookups = new Map<number, SettledLookup>();
  boxLookups.forEach((row, index) => {
    if (!row) return;
    const { element, xpath: path, intersection, afterResize } = row;
    const settledXpath = element?.isConnected ? xpath(element) : null;
    const observed = rules.dui_lookup_intersection(
      settledXpath !== path,
      !!intersection,
      !!afterResize,
      settledXpath !== null,
    );
    lookups.set(index, {
      disconnected: row.disconnected,
      registration: row.registration,
      deliveryTime: row.deliveryTime,
      measuredAtRead: row.measuredAtRead,
      metricAtRead: row.metricAtRead,
      textRun: row.textRun,
      intersection: observed ? true : undefined,
      xpath: path,
      settledXpath,
    });
  });
  return lookups;
}

export function endOpening() {
  rules.dui_read_opened(measurementReads.length, boxLookups.length, askForLayouts());
}

export function forgetPastReads() {
  if (!rules.dui_read_select()) return;
  try {
    const lookups = settledBoxLookups();
    const retained = measurementReads.filter(({ read, lookupIndex = -1 }, at) => {
      const row = lookups.get(lookupIndex);
      putUnits(JSON.stringify([read, row]));
      return !!rules.dui_read_needed(at, lookupIndex, row?.settledXpath === null);
    });
    measurementReads.splice(0, measurementReads.length, ...retained);
    rules.dui_read_lookups();
    for (const [index, row] of lookups) {
      putUnits(JSON.stringify(row));
      if (!rules.dui_lookup_needed(index, row.settledXpath === null)) boxLookups[index] = null;
    }
  } finally {
    rules.dui_read_done();
  }
}

export function bindReadsToNodes(samples: Sample[], lookups: Map<number, SettledLookup>) {
  return samples.map(({ read, lookupIndex = -1, repeatOf }) => {
    const row = lookups.get(lookupIndex);
    const bound: Read = { ...read, repeatOf };
    if (
      row &&
      rules.dui_read_bind(
        read.status === spec.labels[op.UNKNOWN],
        !!read.readTime,
        row.xpath === read.xpath,
        row.settledXpath !== read.xpath,
      )
    ) {
      bound.settledXpath = row.settledXpath;
    }
    return bound;
  });
}

export function measurementReport(
  at: MeasurementSnapshot | null,
  lookups: Map<number, SettledLookup>,
  reads: Read[],
  handles: LiveEvidence,
) {
  function field(name: keyof MeasurementSnapshot, current: () => unknown) {
    const value = at?.[name];
    putUnits(name);
    switch (rules.dui_read_source(!!at, value != null, !!layoutMeasurements.followRectangleReads)) {
      case op.SNAPSHOT:
        return value;
      case op.CURRENT:
        return current();
    }
  }

  return {
    round: layoutMeasurements.round,
    count: field("measurementReadCount", reportedReadCount),
    truncated: field("measurementReadsTruncated", () => measurementReadsTruncated),
    reads,
    viewportScrollReads: field("viewportScrollReads", () => viewportScrollReads),
    intersections: field("intersections", handles.intersectionEvidence),
    lookupCount: field("boxLookupCount", reportedLookupCount),
    lookups: [...lookups.values()],
    unresolvedScrolls: field("unresolvedScrolls", () => handles.unresolvedScrolls),
    elementScrollMoved: field("elementScrollMoved", () => handles.hasElementScroll),
    pendingResizes: field("pendingResizes", () => pendingResizes),
    deliverySnapshot: field("deliverySnapshot", () => handles.deliverySnapshot),
    nonFiniteDimensions: field("dimensionWrites", handles.dimensionWriteEvidence),
    nonFiniteAnswers: field("nonFiniteAnswers", () => nonFiniteLayoutAnswers),
    rectangleMisses: field("rectangleMisses", () => handles.rectangleMisses),
  };
}
