// Host objects are opaque to the replay contract. Keep a single live snapshot
// for the current step and collect only differences when its clock takes it.
export let selectedTimeSnapshot: object | null = null;
export let restCaptured = false;
let sample: (() => void) | undefined;

export function beginReplayStep() {
  sample = undefined;
  selectedTimeSnapshot = null;
  restCaptured = false;
}

export function observeReplayTime(read?: () => void) {
  sample = read;
}

export function captureReplayTime(snapshot: object) {
  selectedTimeSnapshot = snapshot;
  sample?.();
}

export function markRestCaptured() {
  restCaptured = true;
}

// Text probes retain the live node, its observer and the snapshot reply.
// The Rust instance owns path history, dictionaries and replay eligibility.
import { hasElementScroll, viewportScroll } from "../document/control-handles.mts";
import {
  liveAttributeCount,
  liveDocumentSnapshot,
  rectangleBytes,
  requestLayoutSnapshot,
  snapshotAttributeCount,
  snapshotLimit,
  type Reply,
  type Snapshot,
} from "../document/mount-handles.mts";
import { sha256Hex } from "../host/digest.mjs";
import { isText } from "../host/node-type.mts";
import { hostObserver } from "../host/observers.mts";
import type { HostObserver } from "../host/observers.mts";
import { liveResizeEnabled } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import {
  capturingReadTime,
  finiteMeasurement,
  layoutMeasurements,
  rectanglePaths,
  scheduledRectangles,
  measurementReadCount,
  setCapturingReadTime,
  type Box,
} from "../layout/past-reads.mts";
import { scrollStyleRevision } from "../style/cssom-writes.mjs";
import { measurement, putUnits, readUnits, rectangles, rules } from "../worker-rules.mts";

const { glyphs, leaves } = measurement;
for (const path of layoutMeasurements.probePaths ?? []) {
  if (typeof path !== "string") continue;
  putUnits(path);
  rules.dui_glyph_schedule();
}
// The run before measured these at their moment. The box at such a path has its last text only.
for (const row of layoutMeasurements.lookups) {
  if (!row?.textRun || typeof row.xpath !== "string") continue;
  putUnits(row.xpath);
  rules.dui_glyph_schedule();
}
export const scheduledProbePaths = {
  has(key: string) {
    putUnits(key);
    return !!rules.dui_glyph_scheduled();
  },
};

export function probeText(element: Element) {
  if (
    !rules.dui_glyph_leaf(
      element.parentElement === window.document.body,
      leaves.includes(element.localName),
      element.namespaceURI === "http://www.w3.org/1999/xhtml",
    )
  )
    return null;
  const first = element.firstChild;
  const text = first && isText(first) ? first : null;
  if (!rules.dui_glyph_content(element.childNodes.length, !!first, !!text)) return null;
  const style = (element as HTMLElement).style;
  if (
    !rules.dui_glyph_eligible(
      style?.position === "absolute",
      style?.whiteSpace === "pre",
      !!style?.left,
      !!style?.top,
    )
  )
    return null;
  return text?.data ?? "";
}

export function noteTextProbe(key: string, text: string, lookup: boolean) {
  const action = rules.dui_glyph_track(key.length, text.length, lookup);
  if (action === glyphs.SKIP) return false;
  putUnits(key);
  if (!rules.dui_glyph_path()) return false;
  if (action === glyphs.OBSERVE) {
    putUnits(text);
    rules.dui_glyph_observe();
  }
  return true;
}

export function keepTextOpen(key: string) {
  putUnits(key);
  rules.dui_glyph_open();
}

/**
 * Whether a text that no run before announced is measured now. The box that is known for its
 * element is no answer: a run before left it with another text or with none.
 */
export function measuresUnannounced() {
  return !!rules.dui_glyph_unannounced(
    liveResizeEnabled,
    layoutMeasurements.round > 0,
    layoutMeasurements.followRectangleReads === true,
  );
}

function glyphRuns(which: number) {
  const count = rules.dui_glyph_count(which);
  return Array.from({ length: count }, (_, index) =>
    readUnits(rules.dui_glyph_run(which, index), rules.dui_glyph_length(which, index)),
  );
}

export function textProbeReport() {
  if (!rules.dui_glyph_report()) return;
  return { paths: glyphRuns(glyphs.PATHS), texts: glyphRuns(glyphs.OBSERVED) };
}

function liveRuns(text: string, previous: string[]) {
  putUnits(text);
  if (!rules.dui_glyph_start(previous.length)) return previous;
  for (let index = rules.dui_glyph_next(); index >= 0; index = rules.dui_glyph_next()) {
    putUnits(previous[index]);
    rules.dui_glyph_add();
  }
  return glyphRuns(glyphs.LIVE);
}

type TextBatch = {
  element: Element;
  key: string;
  style: string | null;
  revision: number;
  url: string;
  scrollX: number;
  scrollY: number;
  /** Names the page to a caller that keeps it for further texts. */
  page: string;
  boxes: Record<string, Box | null> | null | undefined;
  observer: HostObserver;
};
let textBatch: TextBatch | undefined;

function changedTextBatch(batch: TextBatch, element: Element) {
  return batch.observer.takeRecords().some((row) => {
    const check = rules.dui_glyph_mutation(
      row.target === element,
      row.type === "attributes",
      row.attributeName === "style",
      row.type === "childList",
      row.type === "characterData",
    );
    let same = false;
    let nodes = 0;
    let texts = 0;
    switch (check) {
      case glyphs.STYLE:
        same = batch.style === element.getAttribute("style");
        break;
      case glyphs.CHILDREN:
        for (const list of [row.addedNodes, row.removedNodes]) {
          nodes += list.length;
          for (const node of list) texts += Number(isText(node));
        }
        break;
      case glyphs.CHARACTER:
        same = row.target === element.firstChild;
        break;
    }
    return !!rules.dui_glyph_changed(check, same, nodes, texts);
  });
}

function captureTextBatch(element: Element, key: string, text: string, previous: string[]) {
  const request = layoutMeasurements.readTime;
  if (
    !rules.dui_glyph_layout(
      !!rules.dui_layout_attempt(),
      rules.dui_layout_count(code.REPLIES),
      !!request,
      !!request?.box,
    )
  )
    return;
  const doc = window.document;
  try {
    setCapturingReadTime(true);
    if (snapshotLimit(doc)) return;
    const snapshot = liveDocumentSnapshot(doc);
    const page = sha256Hex(JSON.stringify(snapshot));
    const bytes = JSON.stringify({
      rectangle: true,
      targets: [key],
      probeTexts: previous.length ? liveRuns(text, previous) : [text],
      textPage: page,
      ...snapshot,
    });
    const size = Buffer.byteLength(bytes);
    const frame = rules.dui_glyph_frame(size);
    if (frame === glyphs.SKIP) return;
    const digest = sha256Hex(bytes);
    if (!slot(digest)) requestRectangle(digest, size, NaN, () => bytes);
    const batch: TextBatch = {
      element,
      key,
      style: element.getAttribute("style"),
      revision: scrollStyleRevision,
      url: window.location.href,
      scrollX: viewportScroll.x,
      scrollY: viewportScroll.y,
      page,
      boxes: replies[slot(digest)],
      observer: hostObserver(window, () => {
        batch.observer.disconnect();
        if (textBatch === batch) textBatch = undefined;
      }),
    };
    batch.observer.observe(doc, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true,
    });
    return batch;
  } catch {
    return;
  } finally {
    setCapturingReadTime(false);
  }
}

/**
 * Asks for one more text in the page of the batch, which differs from the present one only in it.
 * Returns false when the caller does not have that page any more, as after an earlier message.
 */
function addText(batch: TextBatch, text: string) {
  const { page, boxes, key, url } = batch;
  if (!boxes || Object.hasOwn(boxes, text)) return true;
  const asked = { rectangle: true, targets: [key], probeTexts: [text], sameTextPage: page };
  const question = JSON.stringify({ ...asked, settledUrl: url });
  if (!rules.dui_glyph_ask(Buffer.byteLength(question))) return true;
  boxes[text] = null;
  try {
    const answer = requestLayoutSnapshot(question);
    Object.assign(boxes, answer);
    return !!answer;
  } catch {
    // The text stays without a size.
    return true;
  }
}

export function textRectangle(element: Element, key: string, text: string) {
  const previous = layoutMeasurements.probeTexts ?? [];
  if (!rules.dui_glyph_live(liveResizeEnabled, text.length, capturingReadTime, hasElementScroll))
    return null;
  putUnits(text);
  if (!rules.dui_glyph_valid() || !element.isConnected || element.ownerDocument !== window.document)
    return null;
  const prior = textBatch;
  if (
    !prior ||
    !rules.dui_glyph_reuse(
      prior.element === element,
      prior.key === key,
      changedTextBatch(prior, element),
      prior.revision === scrollStyleRevision,
      prior.url === window.location.href,
      prior.scrollX === viewportScroll.x,
      prior.scrollY === viewportScroll.y,
    )
  ) {
    prior?.observer.disconnect();
    textBatch = undefined;
    textBatch = captureTextBatch(element, key, text, previous);
  }
  if (textBatch && !addText(textBatch, text)) {
    textBatch.observer.disconnect();
    textBatch = undefined;
    textBatch = captureTextBatch(element, key, text, previous);
  }
  const boxes = textBatch?.boxes;
  const box = boxes && Object.hasOwn(boxes, text) ? boxes[text] : null;
  return finiteMeasurement(box) ? box : null;
}

// One answer belongs to a specific live document. Paths from earlier visits
// can prioritize a reply, but never change its key or supply the answer.
import { virtualNow } from "../time/instant-host.mts";
import {
  clearSiblingLayout,
  clearSweepLayout,
  currentBatch,
  insideUnprovenScroll,
  reuseEquivalentIntersectionBox,
  reuseEquivalentPageExtent,
  saveEquivalentLayout,
  saveSiblingLayout,
  saveSweepLayout,
  siblingBatch,
  sweepBatch,
} from "../document/observations.mts";

const code = rectangles.operations;
type Purpose = keyof typeof rectangles.purposes;
type Answer = Box | number | null;
type Prewrite = Snapshot & { digest: string };
export let readTimeSnapshot: Prewrite | undefined;
export function keepReadTimeSnapshot(snapshot: Prewrite) {
  readTimeSnapshot = snapshot;
}
// Only the host can retain the parsed replies. Slot zero means that
// this document has not yet been sent, null is a known failed reply.
const replies: (Reply | null)[] = [];
function slot(digest: string) {
  putUnits(digest);
  return rules.dui_layout_slot(false, 0, NaN);
}
function requestRectangle(digest: string, size: number, attributes: number, bytes: () => string) {
  putUnits(digest);
  const at = rules.dui_layout_slot(true, size, attributes);
  if (!at) return;
  replies[at] = null;
  replies[at] = requestLayoutSnapshot(bytes());
}
export const rectangleMisses = {
  get layoutLimit() {
    return rules.dui_layout_misses(code.FULL);
  },
  get noReply() {
    return rules.dui_layout_misses(code.NO_REPLY);
  },
  get missingBox() {
    return rules.dui_layout_misses(code.MISSING_BOX);
  },
};
type Delivery = {
  deliveryPossible: () => boolean;
  deliveryRectangle: (
    element: Element,
    key: string,
    snapshot: Snapshot,
    digest: string,
    client?: boolean,
  ) => Box | null | undefined;
  deliveredRectangle: (
    element: Element,
    key: string,
    digest: string | null,
  ) => Box | null | undefined;
};
let delivery: Delivery;
export function bindResizeDelivery(hooks: Delivery) {
  delivery = hooks;
}

function needsPrewriteSample() {
  const request = layoutMeasurements.readTime;
  return !!rules.dui_layout_sampling(
    !!request && !request.box,
    !!rules.dui_layout_compact(!!layoutMeasurements.compactFeedback),
    !!readTimeSnapshot,
    measurementReadCount,
    request?.index ?? NaN,
    !!request?.pair,
  );
}
function siblingBox(element: Element, key: string) {
  const batch = siblingBatch;
  if (!batch) return;
  if (currentBatch(batch, batch.parent === element.parentElement && batch.elements.has(element))) {
    return replyAnswer(batch.boxes, key, code.SIBLINGS, 0);
  }
  clearSiblingLayout();
  return;
}
function sweepBox(element: Element, key: string) {
  if (!sweepBatch) return;
  if (!currentBatch(sweepBatch)) {
    clearSweepLayout();
    return;
  }
  const { digest, limited } = sweepBatch;
  const box = limited
    ? delivery.deliveredRectangle(element, key, digest)
    : digest
      ? replies[slot(digest)]?.[key]
      : undefined;
  if (rules.dui_layout_share(limited, finiteMeasurement(box), !!box?.sizeOnly) && box) return box;
  return null;
}
function shared(element: Element, key: string, purpose: number) {
  if (purpose === code.SIBLINGS) return siblingBox(element, key);
  if (purpose === code.EXTENT) return reuseEquivalentPageExtent(element, key);
  if (purpose !== code.INTERSECTION) return;
  const result = sweepBox(element, key);
  if (result !== undefined) return result;
  const reused = reuseEquivalentIntersectionBox(element, key);
  if (reused !== undefined) rules.dui_layout_share(false, !!reused, false);
  return reused;
}
function layoutRequest(snapshot: Snapshot, bytes: string, key: string, purpose: number) {
  const flags = rules.dui_layout_metadata(
    purpose,
    !!layoutMeasurements.followRectangleReads,
    rectanglePaths.has(key),
    scheduledRectangles.has(key),
    virtualNow() === 0,
  );
  if (!flags) return bytes;
  return rectangleBytes({
    ...snapshot,
    ...(flags & code.PRIORITY ? { rectanglePath: key } : {}),
    ...(flags & code.INITIAL ? { initialIntersection: true } : {}),
  });
}
function replyAnswer(
  reply: Reply | null | undefined,
  key: string,
  purpose: number,
  plan: number,
): Answer {
  const box = reply?.[key];
  const action = rules.dui_layout_answer(
    purpose,
    !!(plan & code.RETRY),
    !!reply,
    finiteMeasurement(box),
    !!box?.sizeOnly,
    Number.isFinite(box?.clientWidth),
    Number.isFinite(box?.pageExtent),
  );
  if (action === code.PAGE) return box?.pageExtent ?? null;
  return action === code.BOX && box ? box : null;
}
function deliveredSample(
  source: number,
  element: Element,
  key: string,
  snapshot: Snapshot,
  digest: string,
) {
  let box: Box | null | undefined;
  switch (source) {
    case code.CLIENT_SAMPLE:
      box = delivery.deliveryRectangle(element, key, snapshot, digest, true);
      break;
    case code.RECENT_SAMPLE:
      box = delivery.deliveredRectangle(element, key, digest);
      break;
    case code.REQUEST_SAMPLE:
      box = delivery.deliveryRectangle(element, key, snapshot, digest);
      break;
    default:
      return null;
  }
  return rules.dui_layout_sample(
    source,
    finiteMeasurement(box),
    !!box?.sizeOnly,
    Number.isFinite(box?.clientWidth),
  )
    ? box
    : null;
}

function measure(element: Element, key: string, purpose: number): Answer {
  const doc = window.document;
  if (snapshotLimit(doc)) return null;
  const sampling = needsPrewriteSample();
  const plan = rules.dui_layout_plan(
    purpose,
    !!layoutMeasurements.followRectangleReads,
    !!rules.dui_layout_compact(!!layoutMeasurements.compactFeedback),
    sampling,
    rules.dui_layout_count(code.REPLIES),
  );
  const observation = !!(plan & code.OBSERVE);
  // A different count can rule out a hit only for this call. A later
  // restoration still needs a digest, even when the budget is exhausted.
  if (plan & code.SKIP) {
    const queued = delivery.deliveryPossible();
    if (
      rules.dui_layout_skip(
        plan,
        queued,
        queued || !!rules.dui_layout_possible(liveAttributeCount(doc)),
      )
    ) {
      if (observation) saveSweepLayout(doc, null, true);
      rules.dui_layout_limit(plan, true);
      return null;
    }
  }
  const snapshot = liveDocumentSnapshot(doc);
  const bytes = rectangleBytes(snapshot);
  const size = Buffer.byteLength(bytes);
  if (rules.dui_layout_frame(size) === code.BYTE_LIMIT) return null;
  const digest = sha256Hex(bytes);
  const shared = rules.dui_layout_delivery(plan, !!slot(digest), false, sampling);
  const delivered = deliveredSample(shared, element, key, snapshot, digest);
  if (delivered) return delivered;
  const action = rules.dui_layout_action(
    purpose,
    plan,
    size,
    rules.dui_layout_count(code.REPLIES),
    !!slot(digest),
  );
  if (action === code.STOP) return null;
  if (action === code.LIMITED) {
    const source = rules.dui_layout_delivery(plan, false, true, sampling);
    const box = deliveredSample(source, element, key, snapshot, digest);
    if (observation) saveSweepLayout(doc, digest, true);
    if (box) return box;
    rules.dui_layout_limit(plan, false);
    return null;
  }
  if (action === code.NEW_LAYOUT) {
    requestRectangle(digest, size, snapshotAttributeCount(snapshot.tree), () =>
      layoutRequest(snapshot, bytes, key, purpose),
    );
  }
  const reply = replies[slot(digest)];
  const keep = rules.dui_layout_retain(purpose, !!reply);
  if (keep & code.KEEP_SIBLINGS) saveSiblingLayout(doc, element.parentElement, reply);
  if (keep & code.KEEP_SWEEP) saveSweepLayout(doc, digest, false);
  if (keep & code.KEEP_EQUIVALENT) saveEquivalentLayout(doc, reply!);
  return replyAnswer(reply, key, purpose, plan);
}

export function currentRectangle(element: Element, key: string, request: "extent"): number | null;
export function currentRectangle(
  element: Element,
  key: string,
  request?: Exclude<Purpose, "extent">,
): Box | null;
export function currentRectangle(
  element: Element,
  key: string,
  request: Purpose = "rectangle",
): Answer {
  const purpose = rectangles.purposes[request];
  const doc = window.document;
  const current =
    element.isConnected && element.ownerDocument === doc && element.getRootNode() === doc;
  if (
    !rules.dui_layout_allowed(
      purpose,
      current,
      capturingReadTime,
      hasElementScroll,
      !!(viewportScroll.x || viewportScroll.y),
    )
  )
    return null;
  const reused = shared(element, key, purpose);
  if (reused !== undefined) return reused;
  const observation = purpose === code.INTERSECTION;
  if (!rules.dui_layout_open(purpose)) return null;
  if ((purpose === code.FLOW || observation) && insideUnprovenScroll(element)) return null;
  try {
    setCapturingReadTime(true);
    return measure(element, key, purpose);
  } catch {
    return null;
  } finally {
    setCapturingReadTime(false);
  }
}
