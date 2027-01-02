// The worker is the only owner of live computed styles and measured boxes.
// Rust clips the probe and decides the outcome. No geometry is synthesized.
import { state } from "../host/artifacts.mjs";
import { window } from "../host/sandbox.mjs";
import { dom, geometry, putUnits, readback, replay, rules } from "../worker-rules.mts";
import { composedParent, realm, type Survey } from "./replay-targets.mts";

// The private replay binding is removed before application code runs.
const measures =
  (state._duiReplay as { measureTargets?: boolean } | undefined)?.measureTargets === true;

const accessNames: Readonly<Record<number, string>> = replay.access;
const accessCodes = new Map(
  Object.entries(accessNames).map(([code, name]) => [name, Number(code)] as const),
);

export function accessCode(name: string | undefined) {
  return accessCodes.get(name ?? "") ?? dom.TARGET_UNKNOWN;
}

type Style = (node: Element) => CSSStyleDeclaration;
export function invisible(
  node: Element,
  style: Style = (element) => realm(element).getComputedStyle(element),
) {
  for (let ancestor: Element | null = node; ancestor; ancestor = composedParent(ancestor)) {
    const { visibility, display, contentVisibility } = style(ancestor);
    putUnits([visibility, display, contentVisibility].join("\0"));
    if (rules.dui_target_unpainted(ancestor === node)) return true;
  }
  return false;
}

export function accessReader(survey: Survey) {
  const cache = new Map<Element, CSSStyleDeclaration>();
  const style: Style = (node) => {
    let item = cache.get(node);
    if (!item) {
      item = realm(node).getComputedStyle(node);
      cache.set(node, item);
    }
    return item;
  };
  const boxes = new Map<Element, DOMRect>();
  function box(node: Element) {
    let result = boxes.get(node);
    if (!result) {
      // Retain the lookup for layout feedback without attributing an
      // unknown probe to the application or invoking its DOM overrides.
      const api = "getBoundingClientRect";
      const found = measures ? measurementBoxFor(node, false, api) : rectangleLookup(node, api);
      const live = rules.dui_geometry_target(measures, !!found.disconnected)
        ? liveMetric(node, found)
        : found;
      // Without a layout of this document, the box of the last one is what there is.
      const { boxes: settled, lookups } = layoutMeasurements;
      const last = rules.dui_geometry_settled(measures, priorLookupIndex, lookups.length)
        ? settled[found.key]
        : null;
      const box = live.box ?? found.box ?? last;
      result = measuredRectFrom(node, api, { ...(live.box ? live : found), box, probe: true });
      boxes.set(node, result);
    }
    return result;
  }
  function probe(node: HTMLElement) {
    if (
      node.getRootNode() !== window.document ||
      node.assignedSlot ||
      rules.dui_survey_omitted(dom.OMIT_LIMIT)
    )
      return dom.TARGET_UNKNOWN;
    const rect = box(node);
    rules.dui_target_start(
      rect.left,
      rect.top,
      rect.right,
      rect.bottom,
      window.innerWidth,
      window.innerHeight,
    );
    for (let ancestor = node.parentElement; ancestor; ancestor = ancestor.parentElement) {
      const { clipPath, overflowX, overflowY, overflow } = style(ancestor);
      putUnits([clipPath, overflowX, overflowY, overflow].join("\0"));
      const clips = rules.dui_target_clips();
      if (clips & dom.CLIP_UNKNOWN) return dom.TARGET_UNKNOWN;
      if (!clips) continue;
      const a = box(ancestor);
      const [x, y] = [!!(clips & dom.CLIPS_X), !!(clips & dom.CLIPS_Y)];
      rules.dui_target_clip(a.left, a.top, a.right, a.bottom, x, y);
    }
    if (rules.dui_target_status() !== dom.TARGET_ELIGIBLE) return rules.dui_target_status();
    const own = style(node);
    for (const other of survey.all) {
      if (other.getRootNode() !== window.document || other.contains(node) || node.contains(other))
        continue;
      const css = style(other);
      putUnits(`${css.position}\0${css.pointerEvents}`);
      if (!rules.dui_target_covers() || invisible(other, style)) continue;
      const r = box(other);
      const later = !!(
        node.compareDocumentPosition(other) & window.Node.DOCUMENT_POSITION_FOLLOWING
      );
      rules.dui_target_cover(
        r.left,
        r.top,
        r.right,
        r.bottom,
        Number(own.zIndex) || 0,
        Number(css.zIndex) || 0,
        later,
        node.parentElement === other.parentElement && (!css.clipPath || css.clipPath === "none"),
      );
    }
    return rules.dui_target_status();
  }
  return (node: HTMLElement, disabled: boolean) => {
    const hidden = invisible(node, style);
    const focus = rules.dui_target_access(disabled, hidden, false, true);
    let pointer = rules.dui_target_access(
      disabled,
      hidden,
      style(node).pointerEvents === "none",
      true,
    );
    if (pointer === dom.TARGET_ELIGIBLE) pointer = probe(node);
    const point =
      pointer === dom.TARGET_ELIGIBLE || pointer === dom.TARGET_OCCLUDED
        ? [rules.dui_target_x(), rules.dui_target_y()]
        : undefined;
    return {
      focus: accessNames[focus],
      pointer: accessNames[pointer],
      point,
      slotted: !!node.assignedSlot || undefined,
    };
  };
}

// Element identity, DOM getters, snapshots and callback handles stay in this
// document. The worker rules decide which measurement is usable.
import { isElement } from "../host/node-type.mts";
import { xpath } from "../host/paths.mts";
import { sha256Hex } from "../host/digest.mjs";
import { height, liveResizeEnabled, width } from "../host/options.mts";
import { documentParsingMode } from "../network/served-resources.mts";
import {
  bindReadbackGeometry,
  boxLookups,
  boxLookupsAligned,
  capturingReadTime,
  finiteMeasurement,
  layoutMeasurements,
  movedMetrics,
  rectanglePaths,
  measurementBoxFor,
  measurementReadCount,
  nodeConnected,
  nodeDocument,
  nodeRoot,
  noteNonFiniteLayoutAnswer,
  noteViewportScrollRead,
  priorLookupIndex,
  recordMeasurementRead,
  rectMeasurementAnswer,
  roundedMeasurement,
  setCapturingReadTime,
  type Box,
} from "../layout/past-reads.mts";
import { dimensionWritesTruncated, sameDimensionWrites } from "../document/mutation-handles.mts";
import {
  currentRectangle,
  keepReadTimeSnapshot,
  noteTextProbe,
  keepTextOpen,
  probeText,
  scheduledProbePaths,
  textRectangle,
} from "../report/replay-time.mts";
import {
  elementScrollOffset,
  hasElementScroll,
  viewportScroll,
} from "../document/control-handles.mts";
import { liveDocumentSnapshot, snapshotLimit } from "../document/mount-handles.mts";
import { scrollStyleRevision } from "../style/cssom-writes.mjs";

type Found = ReturnType<typeof measurementBoxFor>;
type Prior = (typeof layoutMeasurements.lookups)[number];
type Styled = Element & { style?: CSSStyleDeclaration };
const code = geometry.codes;
const { bounding, rects } = readback;
const numeric = (n: unknown) => (typeof n === "number" ? n : NaN);
export const NUMBER_PROPERTIES = geometry.numbers;

export function rectObject(x: number, y: number, width: number, height: number) {
  return {
    x,
    y,
    width,
    height,
    top: y,
    right: x + width,
    bottom: y + height,
    left: x,
    toJSON() {
      return {
        x: this.x,
        y: this.y,
        width: this.width,
        height: this.height,
        top: this.top,
        right: this.right,
        bottom: this.bottom,
        left: this.left,
      };
    },
  };
}
export function unknownRect() {
  return rectObject(NaN, NaN, NaN, NaN);
}
export function transformNeedsVisualRect(element: Element) {
  for (let node: Styled | null = element; node; node = node.parentElement) {
    putUnits(
      `${node.style?.getPropertyValue?.("transform") ?? ""} ${node.getAttribute?.("transform") ?? ""}`,
    );
    if (rules.dui_geometry_visual()) return true;
  }
  return false;
}

let readTimeTarget: Element | undefined;
const measuredParents = new WeakSet<Element>();

function textAnswer(
  element: Element,
  found: Found,
  text: string | null,
  plan: number,
): Found | undefined {
  const box = plan & code.READ_TEXT ? textRectangle(element, found.key, text!) : null;
  const dictionary: readonly (string | null)[] | undefined = layoutMeasurements.probeTexts;
  const ordinal = dictionary?.indexOf(text);
  const result = rules.dui_geometry_text_result(plan, !!box, (ordinal ?? -1) >= 0);
  if (result & code.KEEP_OPEN) keepTextOpen(found.key);
  const row = boxLookups[found.lookupIndex];
  if (result & code.CHECK_FRESH) return;
  if (row && (result & code.RECORD_TEXT)) {
    row.textRun = [
      result & code.HASH_TEXT ? sha256Hex(text!) : ordinal,
      box ? numeric(box.x) - viewportScroll.x : null,
      box ? numeric(box.y) - viewportScroll.y : null,
      box?.width,
      box?.height,
    ];
  }
  return { ...found, box, readTime: box ? true : undefined };
}

function scheduled(element: Element, api: string, found: Found, prior: Prior) {
  const row = boxLookups[found.lookupIndex];
  const recheck = rules.dui_geometry_recheck(
    boxLookupsAligned,
    !!prior?.measuredAtRead,
    prior?.xpath === found.key,
  );
  const plan = rules.dui_geometry_schedule(
    liveResizeEnabled,
    capturingReadTime,
    !!layoutMeasurements.followRectangleReads,
    api === bounding,
    !!found.box,
    !!recheck,
    !!row,
    rectanglePaths.has(found.key),
    rectanglePaths.size,
  );
  if (plan & code.RETRY) rectanglePaths.add(found.key);
  if (!(plan & code.READ)) return;
  const box = currentRectangle(element, found.key);
  if (!rules.dui_geometry_measured(plan, !!box, api === bounding)) return;
  if (row) row.measuredAtRead = true;
  return { ...found, box, readTime: box ? true : undefined };
}

function sibling(element: Styled, api: string, found: Found) {
  if (
    !rules.dui_geometry_flow(
      liveResizeEnabled,
      api === bounding,
      capturingReadTime,
      !!layoutMeasurements.readTime,
    )
  )
    return;
  const parent = element.parentElement;
  const action = rules.dui_geometry_sibling(
    !!parent,
    !!parent && element.isConnected,
    !!found.box,
    !!found.box?.hidden,
    !!found.box?.inline,
    measuredParents.has(parent!),
  );
  if (action === code.CONFIRM) measuredParents.add(parent!);
  if (action !== code.READ) return;
  putUnits(element.style?.position ?? "");
  if (!rules.dui_geometry_in_flow()) return;
  const box = currentRectangle(element, found.key, "siblings");
  if (
    rules.dui_geometry_flow_box(
      !!box,
      !!viewportScroll.x,
      !!viewportScroll.y,
      !!box?.viewportAnchored,
    )
  ) {
    return { ...found, box: box!, readTime: true, repeatable: false };
  }
}

function beforeWrite(element: Element, api: string, found: Found) {
  const request = layoutMeasurements.readTime;
  if (!request || capturingReadTime) return found;
  const prior = request.box && request.unknownPrefix?.[measurementReadCount];
  const action = rules.dui_geometry_prewrite(
    measurementReadCount,
    numeric(request.index),
    boxLookupsAligned && prior?.api === api && prior.xpath === found.key,
    !!request.previousBox && api === bounding && found.key === request.previousXpath,
    found.key === request.xpath,
    api === request.api,
    !!request.pair && api === rects && element === readTimeTarget,
  );
  if (action === code.SAME) return found;
  if (action === code.ABSENT) return { ...found, box: null };
  const unproven = request.box ? { ...found, box: null } : found;
  if (
    !boxLookupsAligned ||
    !rules.dui_geometry_replay(
      element.isConnected,
      !!(hasElementScroll || viewportScroll.x || viewportScroll.y),
      dimensionWritesTruncated > 0,
      sameDimensionWrites(request.priorWrites ?? []),
    )
  )
    return unproven;
  try {
    setCapturingReadTime(true);
    const doc = window.document;
    if (snapshotLimit(doc)) return unproven;
    const snapshot = liveDocumentSnapshot(doc);
    const bytes = JSON.stringify(snapshot);
    if (!rules.dui_geometry_sample_bytes(Buffer.byteLength(bytes))) return unproven;
    const digest = sha256Hex(bytes);
    const box = action === code.PREVIOUS ? request.previousBox : request.box;
    const proof = rules.dui_geometry_proof(
      action === code.FIRST,
      !!found.box,
      !!request.box,
      request.digest === digest,
      finiteMeasurement(box),
    );
    if (proof === code.RETRY) keepReadTimeSnapshot({ ...snapshot, digest });
    if (proof !== code.CONFIRM) return unproven;
    if (action === code.FIRST) readTimeTarget = element;
    return { ...found, box, readTime: true };
  } catch {
    return unproven;
  } finally {
    setCapturingReadTime(false);
  }
}

function liveMetric(element: Element, found: Found): Found {
  const box = currentRectangle(element, found.key);
  const row = boxLookups[found.lookupIndex];
  if (row) row.measuredAtRead = true;
  return { ...found, box, repeatable: false, readTime: box ? true : undefined };
}

export function rectangleLookup(element: Element, api: string): Found {
  const prior = layoutMeasurements.lookups[priorLookupIndex];
  let found = measurementBoxFor(element, false, api);
  if (found.disconnected) return found;
  const text = probeText(element as HTMLElement);
  const source = rules.dui_geometry_source(
    text !== null && !noteTextProbe(found.key, text, !!boxLookups[found.lookupIndex]),
    scheduledProbePaths.has(found.key),
    !!found.deliveryTime,
    !!found.flowRead,
    liveResizeEnabled,
    movedMetrics.has(found.key),
    capturingReadTime,
  );
  const plan = rules.dui_geometry_text_plan(
    source,
    text !== null,
    liveResizeEnabled,
    layoutMeasurements.round > 0,
    layoutMeasurements.followRectangleReads === true,
  );
  if (plan & code.CLEAR_STORED) {
    found = { ...found, box: null, rectSize: undefined, repeatOf: undefined, repeatable: false };
    const answer = textAnswer(element, found, text, plan);
    if (answer) return answer;
  } else if (plan & code.KEEP_OPEN) {
    keepTextOpen(found.key);
  }
  if (source === code.DIRECT) return found;
  if (source === code.CURRENT) return liveMetric(element, found);
  return (
    scheduled(element, api, found, prior) ??
    sibling(element, api, found) ??
    beforeWrite(element, api, found)
  );
}
// Accessing computed transforms and offsets can call the app. Do not make
// either lookup before a hidden box or an empty inline list is handled.
export function measuredRectFrom(element: Element, api: string, found: Found) {
  const box = found.box;
  if (rules.dui_geometry_list(!!box?.hidden, false) === code.EMPTY) {
    const rect = rectObject(0, 0, 0, 0);
    recordMeasurementRead(element, api, found, rectMeasurementAnswer(rect));
    return rect;
  }
  const visual = !!box && (transformNeedsVisualRect(element) || box.visualRectRequired === true);
  const offset = elementScrollOffset(element);
  const size = found.rectSize;
  const sizeCandidate = !!size && !box && api === bounding;
  const kind = rules.dui_geometry_rect(
    !!box,
    visual,
    box?.visualStatus === "unresolved",
    !!offset,
    sizeCandidate && !transformNeedsVisualRect(element),
    numeric(size?.width),
    numeric(size?.height),
  );
  if (!box || !offset || kind === code.UNKNOWN) {
    recordMeasurementRead(element, api, { ...found, box: null });
    if (!found.probe) noteNonFiniteLayoutAnswer(element, api);
    return kind === code.SIZE
      ? rectObject(NaN, NaN, numeric(size?.width), numeric(size?.height))
      : unknownRect();
  }
  const useVisual = kind === code.VISUAL;
  const rect = rectObject(
    rules.dui_geometry_origin(
      numeric(useVisual ? (box.visualX ?? box.x) : box.x),
      viewportScroll.x,
      offset.x,
    ),
    rules.dui_geometry_origin(
      numeric(useVisual ? (box.visualY ?? box.y) : box.y),
      viewportScroll.y,
      offset.y,
    ),
    numeric(useVisual ? (box.visualWidth ?? box.width) : box.width),
    numeric(useVisual ? (box.visualHeight ?? box.height) : box.height),
  );
  recordMeasurementRead(element, api, found, rectMeasurementAnswer(rect));
  return rect;
}

function field(box: Box | null | undefined, api: string) {
  return box ? (Reflect.get(box, api) as unknown) : undefined;
}

function measuredNumber(element: Element, api: string, index: number) {
  const kind = rules.dui_geometry_kind(index);
  const root = element === window.document.documentElement;
  const size = rules.dui_geometry_access(kind, root, false);
  let found = measurementBoxFor(element, !!(size & code.LOOKUP_SIZE), api);
  if (size & code.READ_CLIENT && found.box?.sizeOnly) {
    const box = rules.dui_geometry_client(
      liveResizeEnabled,
      boxLookupsAligned,
      Number.isFinite(field(found.box, api)),
    )
      ? currentRectangle(element, found.key, "clientSize")
      : null;
    found = { ...found, box, readTime: box ? true : undefined };
  }
  const standards = root && window.document.compatMode === "CSS1Compat";
  const access = standards ? rules.dui_geometry_access(kind, root, true) : size;
  const row = boxLookups[found.lookupIndex];
  const plan = rules.dui_geometry_metric(
    kind,
    liveResizeEnabled,
    !!(capturingReadTime || found.disconnected || found.flowRead || found.deliveryTime),
    movedMetrics.has(found.key),
    !!layoutMeasurements.followRectangleReads,
    !!(access & code.ROOT_CLIENT),
    !!found.box,
    found.key.length,
    !!row,
    rectanglePaths.has(found.key),
    rectanglePaths.size,
  );
  if (plan & code.RETRY) rectanglePaths.add(found.key);
  if (plan & code.READ) {
    found = liveMetric(element, found);
    if (row) row.metricAtRead = [api, field(found.box, api) ?? null];
  }
  let proof = found.box;
  let value = field(proof, api);
  if (access & code.ROOT_SCROLL) {
    const tall = !!(kind & code.TALL);
    const key = tall ? "viewportScrollHeight" : "viewportScrollWidth";
    proof = rules.dui_geometry_client(
      liveResizeEnabled,
      documentParsingMode(window.document) === "no-quirks" && rectanglePaths.has(found.key),
      Number.isFinite(proof?.[key]),
    )
      ? currentRectangle(element, found.key)
      : null;
    value = proof?.[key];
    noteViewportScrollRead(tall, value);
    if (row) row.metricAtRead = [api, value ?? null];
  }
  if (access & code.ROOT_CLIENT) proof ??= { viewportRootClientArea: true };
  const answer = rules.dui_geometry_value(
    kind,
    root,
    standards,
    !!found.disconnected,
    numeric(value),
    width,
    height,
  );
  const known = Number.isFinite(answer);
  recordMeasurementRead(
    element,
    api,
    known
      ? { ...found, box: proof }
      : { ...found, box: null, metricUnavailable: found.box ? true : undefined },
    roundedMeasurement(answer),
  );
  if (!known) noteNonFiniteLayoutAnswer(element, api);
  return answer;
}

function measuredClientRects(element: Element) {
  const found = rectangleLookup(element, rects);
  const kind = rules.dui_geometry_list(!!found.box?.hidden, !!found.box?.inline);
  if (kind === code.EMPTY) {
    recordMeasurementRead(element, rects, found);
    return [];
  }
  if (kind === code.INLINE) {
    recordMeasurementRead(element, rects, { ...found, box: null });
    noteNonFiniteLayoutAnswer(element, rects);
    return [unknownRect()];
  }
  return [measuredRectFrom(element, rects, found)];
}

const ancestor = Object.getOwnPropertyDescriptor(
  window.Range.prototype,
  "commonAncestorContainer",
)?.get;
function rangeGeometry(range: Range, list: boolean) {
  if (!ancestor) throw new TypeError("Missing Range.commonAncestorContainer");
  const node: Node = ancestor.call(range);
  const element = isElement(node) ? node : (node.parentElement ?? node);
  const api = list ? "Range.getClientRects" : "Range.getBoundingClientRect";
  const connected = !!nodeConnected.call(node);
  const own = !connected && nodeDocument.call(node) === window.document;
  const shadow = own && nodeRoot.call(node) instanceof window.ShadowRoot;
  const empty = rules.dui_geometry_fragments(connected, own, shadow) === code.EMPTY;
  const found = { key: xpath(element), box: empty ? { hidden: true } : null };
  const rect = empty ? rectObject(0, 0, 0, 0) : unknownRect();
  recordMeasurementRead(
    element as Element,
    api,
    found,
    empty && !list ? rectMeasurementAnswer(rect) : undefined,
  );
  if (!empty) noteNonFiniteLayoutAnswer(element, api);
  if (!list) return rect;
  const result = empty ? [] : [rect];
  Object.defineProperty(result, "item", {
    value(this: typeof result, index: number) {
      return this[index >>> 0] ?? null;
    },
  });
  return result;
}

export function installMeasuredGeometry() {
  bindReadbackGeometry({
    currentRectangle,
    get hasElementScroll() {
      return hasElementScroll;
    },
    get scrollStyleRevision() {
      return scrollStyleRevision;
    },
    viewportScroll,
  });
  Object.defineProperties(window.Range.prototype, {
    getBoundingClientRect: {
      configurable: true,
      writable: true,
      value(this: Range) {
        return rangeGeometry(this, false);
      },
    },
    getClientRects: {
      configurable: true,
      writable: true,
      value(this: Range) {
        return rangeGeometry(this, true);
      },
    },
  });
  const prototypes = [
    window.Element?.prototype,
    window.HTMLElement?.prototype,
    window.SVGElement?.prototype,
  ].filter((prototype, index, all) => prototype && all.indexOf(prototype) === index);
  for (const prototype of prototypes) {
    Object.defineProperty(prototype, bounding, {
      configurable: true,
      writable: true,
      value(this: Element) {
        return measuredRectFrom(this, bounding, rectangleLookup(this, bounding));
      },
    });
    Object.defineProperty(prototype, rects, {
      configurable: true,
      writable: true,
      value(this: Element) {
        return measuredClientRects(this);
      },
    });
  }
  for (const prototype of prototypes) {
    for (const [index, name] of NUMBER_PROPERTIES.entries()) {
      Object.defineProperty(prototype, name, {
        configurable: true,
        get(this: Element) {
          return measuredNumber(this, name, index);
        },
      });
    }
  }
}
