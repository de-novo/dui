// Mutation observers, including observers on closed shadow roots, must
// use this Window's handles. Only identity and connectivity cross into Rust.
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { hostObserver } from "../host/observers.mts";
import { scriptObserver } from "../host/script-observers.mts";
import { isElement, nodeKind } from "../host/node-type.mts";
import { documentScriptsMode } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { shippedPaths } from "../provenance/elements.mjs";
import { dom, geometry, mutationCounts, putText, putUnits, rules } from "../worker-rules.mts";

const { document } = window;
const rootOf = window.Node.prototype.getRootNode;
const seen = new WeakSet<Element>();
const roots = new WeakSet<Node>();
const shipped = [...document.querySelectorAll("*")];
const shadowOf = (node: Element) => idlUtils.implForWrapper(node)?._shadowRoot;

export function hasShadowTree(node: Element) {
  return Boolean(shadowOf(node));
}

export function connectedAdditions() {
  return [...document.querySelectorAll("*")].filter((el) => !shippedPaths.has(el)).length;
}

export function documentMutationEvidence() {
  if (!documentScriptsMode) return undefined;
  rules.dui_dom_scan();
  for (const el of document.querySelectorAll("*")) {
    rules.dui_dom_live(shippedPaths.has(el), seen.has(el), hasShadowTree(el));
  }
  return mutationCounts(shipped.filter((el) => !el.isConnected).length);
}

function insert(el: Element, added: Set<Node>, separate = false) {
  const action = rules.dui_dom_insert(shippedPaths.has(el), seen.has(el), separate);
  if (action & dom.REMEMBER) seen.add(el);
  if (action & dom.FOLLOW) {
    for (const child of el.children) insert(child, added, added.has(child));
  }
}

function observe(records: MutationRecord[]) {
  const added = new Set(records.flatMap((record) => [...record.addedNodes]));
  for (const row of records) {
    const shadow = roots.has(row.target) || roots.has(rootOf.call(row.target));
    if (!rules.dui_dom_mutation(putText(row.type), shadow)) continue;
    for (const node of row.addedNodes) if (isElement(node)) insert(node, added);
    for (const node of row.removedNodes) {
      if (isElement(node)) rules.dui_dom_remove(node.querySelectorAll("*").length);
    }
  }
}

export const timeMutatedElements = new WeakSet<Node>();
export const timeInsertedNodes = new WeakSet<Node>();
export const timerMutatedElements = new WeakSet<Node>();
export const timerInsertedNodes = new WeakSet<Node>();
function stamp(event: number, node: Node, target: Node) {
  const role = rules.dui_dom_timer(
    event,
    nodeKind(node),
    nodeKind(target),
    !!rules.dui_task_timed(),
  );
  if (role & dom.TO_INSERTED) {
    timerInsertedNodes.add(node);
    if (role & dom.LATE) timeInsertedNodes.add(node);
  }
  const changed = role & dom.TO_ELEMENT ? target : role & dom.TO_PARENT ? node.parentElement : null;
  if (changed) {
    timerMutatedElements.add(changed);
    if (role & dom.LATE) timeMutatedElements.add(changed);
  }
}

// Use the original DOM method for both open and closed roots. A page
// can replace isConnected, and an adopted host can be live in another document.
function shadowRecords(records: MutationRecord[], current = true) {
  for (const row of records) {
    const live = rootOf.call(row.target, { composed: true }) === document;
    if (rules.dui_task_mutation(live, current)) stampRecord(row);
  }
}

function attributeTimeMutations(records: MutationRecord[]) {
  if (!rules.dui_task_mutation(records.length > 0, true)) return;
  for (const row of records) stampRecord(row);
}

function stampRecord(row: MutationRecord) {
  if (row.type === "childList") {
    for (const node of row.addedNodes) stamp(dom.TIMER_ADD, node, row.target);
    for (const node of row.removedNodes) stamp(dom.TIMER_REMOVE, node, row.target);
  } else {
    stamp(row.type === "characterData" ? dom.TIMER_TEXT : dom.TIMER_EDIT, row.target, row.target);
  }
}

export let documentScriptObserver: MutationObserver | undefined;
let timeObserver: MutationObserver;
// Each shadow root is registered once. Disconnecting a document monitor
// must never detach these registrations from their live roots.
let shadowTimeObserver: MutationObserver;
const timeObserverOptions = {
  childList: true,
  subtree: true,
  attributes: true,
  characterData: true,
};

export function installTimeObserver() {
  timeObserver = hostObserver(window, attributeTimeMutations);
  shadowTimeObserver = hostObserver(window, (records) => shadowRecords(records));
}

export function beginTimeObservation() {
  // Do not charge undelivered, earlier mutations to this callback.
  shadowRecords(shadowTimeObserver.takeRecords(), false);
  timeObserver.observe(window.document, timeObserverOptions);
}

export function stopTimeObservation() {
  timeObserver.disconnect();
  shadowTimeObserver.takeRecords();
}

export function finishTimeObservation() {
  attributeTimeMutations(timeObserver.takeRecords());
  shadowRecords(shadowTimeObserver.takeRecords());
  timeObserver.disconnect();
}
export function installDocumentMutationObserver() {
  if (!documentScriptsMode) return;
  documentScriptObserver = scriptObserver(window, observe);
  documentScriptObserver.observe(document.documentElement, timeObserverOptions);
}
function observeRoot(root: ShadowRoot) {
  if (roots.has(root)) return;
  roots.add(root);
  shadowTimeObserver.observe(root, timeObserverOptions);
  documentScriptObserver?.observe(root, timeObserverOptions);
}
export function installShadowRootObservation() {
  const original = window.Element.prototype.attachShadow;
  if (!original) return;
  window.Element.prototype.attachShadow = function attachShadow(init) {
    const root = original.call(this, init);
    observeRoot(root);
    return root;
  };
  for (const element of document.querySelectorAll("*")) {
    const impl = shadowOf(element);
    if (impl) observeRoot(idlUtils.wrapperForImpl(impl));
  }
}

// Style identity stays in the document. Rust classifies the bounded string
// arguments without coercing application values or retaining the text.
import { lastNonFiniteRead, measurementReadCount } from "../layout/past-reads.mts";
import type { PriorWrite } from "../layout/past-reads.mts";
type Write = PriorWrite & { snapshotXpath?: string };

export const dimensionWrites: Write[] = [];
export const writesByStyle = new WeakMap<CSSStyleDeclaration, Write[]>();
export let dimensionWritesTruncated = 0;

export function recordDimensionWrite(
  style: CSSStyleDeclaration,
  property: unknown,
  value: unknown,
) {
  if (
    typeof property !== "string" ||
    typeof value !== "string" ||
    !rules.dui_dimension_candidate(property.length, value.length)
  )
    return;
  putUnits(property + value);
  const action = rules.dui_dimension_write(property.length, dimensionWrites.length);
  if (action === geometry.codes.TRUNCATED) dimensionWritesTruncated++;
  if (action !== geometry.codes.SAVE) return;
  const row = {
    property,
    afterRead: measurementReadCount,
    precedingNonFiniteRead: lastNonFiniteRead,
  };
  dimensionWrites.push(row);
  const writes = writesByStyle.get(style) ?? [];
  writes.push(row);
  writesByStyle.set(style, writes);
}

export function sameDimensionWrites(prior: PriorWrite[]) {
  return (
    dimensionWrites.length === prior.length &&
    dimensionWrites.every((row, i) => {
      const old = prior[i];
      return !!rules.dui_geometry_write_matches(
        old?.property === row.property,
        row.afterRead,
        old?.afterRead ?? NaN,
        row.precedingNonFiniteRead ?? -1,
        old?.precedingNonFiniteRead === null ? -1 : (old?.precedingNonFiniteRead ?? NaN),
      );
    })
  );
}

export function dimensionWriteEvidence() {
  if (dimensionWrites.length)
    return {
      writes: dimensionWrites.map((row) => ({ ...row })),
      truncated: dimensionWritesTruncated,
    };
}
