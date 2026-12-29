// Object references and exact JS string identity stay with the live DOM.
// The same Rust rules handle the initial document and each later snapshot.
import { executableClassicScript } from "../scripts/module-types.mts";
import { assetPrefix, html, state } from "../host/artifacts.mjs";
import { sha256Hex } from "../host/digest.mjs";
import { content, isElement, isText, localName, nodeValue } from "../host/node-type.mts";
import { hostObserver, namesEveryChange } from "../host/observers.mts";
import { documentScriptsMode, entryOverride } from "../host/options.mts";
import { childPaths, xpath } from "../host/paths.mts";
import { mountedFlags } from "../host/reflection.mts";
import { window } from "../host/sandbox.mjs";
import { finiteMeasurement, movedIntersections } from "../layout/past-reads.mts";
import { controlStateRevision, scrollStyleRevision } from "../style/cssom-writes.mjs";
import { dom, putUnits, readUnits, rectangles, rules } from "../worker-rules.mts";
import {
  currentScrollEvidence,
  hasElementScroll,
  scrolledElements,
  viewportScroll,
} from "./control-handles.mts";
import type { Reply } from "./mount-handles.mts";

const { document } = window;
const traversal = window.NodeFilter.SHOW_ELEMENT | window.NodeFilter.SHOW_TEXT;
export const mappedDocument = state._duiMappedDocument;
export const sitePrefix = mappedDocument?.route ? assetPrefix : undefined;
const binding = rules.dui_dom_binding(
  mappedDocument?.path === window.location.pathname,
  mappedDocument != null && mappedDocument.sha256 === sha256Hex(html),
  Boolean(sitePrefix),
  documentScriptsMode,
  Boolean(state.archivedRoute),
  Boolean(entryOverride),
  Boolean(document.querySelector('script[type="module" i]')),
);
export const mappedPath = Boolean(binding & dom.MAPPED);
export const archivedClassicBoot = Boolean(binding & dom.ARCHIVED_CLASSIC);
export const initialChildren = new WeakMap<Element, Node[]>();
export const initialContent = new WeakSet<Node>();
export const containers = new WeakMap<Element, number>();

function scriptFlags(script: Element) {
  const external = Boolean((script as HTMLScriptElement).src);
  return rules.dui_dom_script(
    external,
    !external && executableClassicScript(script),
    Boolean(script.textContent.trim()),
  );
}
export function indexInitialChildren() {
  for (const element of document.querySelectorAll("*")) {
    const nodes = [...element.childNodes].filter((node) => content(node) & dom.MARKUP);
    initialChildren.set(element, nodes);
    for (const child of nodes) initialContent.add(child);
    const children = element.children;
    let scripts = 0;
    if (archivedClassicBoot) {
      for (const child of children) {
        if (
          child.localName === "script" &&
          scriptFlags(child) === (dom.INLINE_CLASSIC | dom.INLINE_DATA)
        )
          scripts++;
      }
    }
    containers.set(
      element,
      rules.dui_dom_container(archivedClassicBoot, children.length, nodes.length, scripts),
    );
  }
}

export function bodyElements() {
  return document.body?.querySelectorAll("*") ?? [];
}
const body = bodyElements();
export const initialBodyElements = body.length;
export const initialMeaningfulBodyElements = Array.from(body).filter(
  (el) => content(el) & dom.MARKUP,
).length;
export const initialShell = new Set<Node>();
for (const node of document.body?.childNodes ?? []) {
  const role = content(node);
  if (role & dom.SHELL_CHILD) initialShell.add(node);
  if (role & dom.DESCEND) {
    for (const child of node.childNodes) {
      if (content(child) & dom.MARKUP) initialShell.add(child);
    }
  }
}
const scripts = [...document.querySelectorAll("script")].map(scriptFlags);
export const shellInlineScriptData = scripts.filter((flags) => flags & dom.INLINE_DATA).length;
export const shellExecutableInlineScripts = scripts.filter(
  (flags) => flags & dom.INLINE_CLASSIC,
).length;
export const shellModuleScripts = document.querySelectorAll('script[type="module"][src]').length;

export function mainContent() {
  const mains = document.querySelectorAll("main");
  const main = mains[0];
  if (!main) return null;
  const headings = [...main.querySelectorAll("h1")];
  let primary = 0;
  const records = headings.map((node, i) => {
    const title = node.textContent;
    const article = node.closest("article");
    primary = rules.dui_dom_heading(
      primary,
      headings.length,
      i + 1,
      main.contains(article),
      Boolean(node.closest('[hidden],[aria-hidden="true" i],[inert]')),
      Boolean(title.trim()),
    );
    return { node, title, article };
  });
  const text = main.textContent.trim();
  const title = records[primary - 1]?.title ?? "";
  if (!rules.dui_dom_main(mains.length, primary, text === title.trim())) return null;
  return { main, records, primary, text, title };
}
export const original = mappedPath ? mainContent() : null;
export function headingsMatch(current: ReturnType<typeof mainContent>) {
  if (!original || !current) return false;
  return (
    original.primary === current.primary &&
    original.records.length === current.records.length &&
    original.records.every(({ node, title, article }, index) => {
      const now = current.records[index];
      return rules.dui_dom_heading_matches(
        index + 1 === original.primary,
        node === now.node,
        article === now.article,
        title === now.title,
      );
    })
  );
}

// Zero is reserved for a wrapper or sibling that was added after parsing.
export const mountedBody = binding & dom.CAPTURE_BODY ? document.body : null;
function* walk(body: Element) {
  const walker = document.createTreeWalker(body, traversal);
  for (let node: Node | null = body; node; node = walker.nextNode()) yield node;
}
type Initial = { position: number; text: string | null; flags: number };
const initial = new WeakMap<Node, Initial>();
let count = 0;
const flagsOf = (node: Node) => (isElement(node) ? mountedFlags(node) : 0);
if (mountedBody) {
  for (const node of walk(mountedBody)) {
    initial.set(node, { position: ++count, text: nodeValue(node), flags: flagsOf(node) });
  }
}

export function retainedBody() {
  if (!mountedBody) return false;
  let visited = 0;
  for (const node of walk(mountedBody)) {
    const before = initial.get(node);
    visited = rules.dui_dom_visit(
      visited,
      before?.position ?? 0,
      before?.text === nodeValue(node),
      before?.flags ?? 0,
      flagsOf(node),
    );
    if (visited < 0) break;
  }
  return Boolean(rules.dui_dom_retained(document.body === mountedBody, count, visited));
}

// Private observers cover both pending records and records delivered at a
// microtask boundary. The live document owns the weak keys and reply objects.
const code = rectangles.equivalence;
export let checkingSweep = false;
export function setCheckingSweep(checking: boolean) {
  checkingSweep = checking;
}
const watch = { attributes: true, childList: true, subtree: true, characterData: true };

function batch(doc: Document, clear: () => void) {
  const observer = hostObserver(window, clear);
  observer.observe(doc, watch);
  return { observer, revision: scrollStyleRevision, url: window.location.href, ...viewportScroll };
}
type Batch = ReturnType<typeof batch>;

// What changed since the scripts began. Rust keeps the names and decides when they prove nothing.
const change = rectangles.changes;
const sheets = "style,link";
// A sheet of the page can finish loading after the log began, which is no change.
const disabledSheets = () => Array.from(document.styleSheets).filter((sheet) => sheet.disabled);
function sameSheets(old: StyleSheet[], now: StyleSheet[]) {
  return old.length === now.length && old.every((sheet, index) => sheet === now[index]);
}
let changeLog:
  | { observer: MutationObserver; styles: number; controls: number; disabled: StyleSheet[] }
  | undefined;
function logChanges(records: MutationRecord[]) {
  for (const record of records) {
    const { target, oldValue, attributeName } = record;
    const owner = isElement(target) ? target : target.parentElement;
    const sheet = !!owner?.closest(sheets);
    if (record.type !== "attributes") {
      const holds = [...record.addedNodes, ...record.removedNodes].some(
        (node) => isElement(node) && (node.matches(sheets) || !!node.querySelector(sheets)),
      );
      rules.dui_changes_state(change.STRUCTURE | (sheet || holds ? change.SHEETS : 0));
      continue;
    }
    putUnits(attributeName ?? "");
    const value = rules.dui_changes_attribute(sheet, !!record.attributeNamespace);
    if (!value || !owner) continue;
    const current = owner.getAttribute(attributeName!) ?? "";
    if (value === change.CLASSES) {
      putUnits((oldValue ?? "") + current);
      rules.dui_changes_classes(oldValue?.length ?? 0);
      continue;
    }
    for (const text of [oldValue ?? "", current]) {
      putUnits(text);
      rules.dui_changes_style();
    }
  }
}
export function startChangeLog() {
  if (!namesEveryChange) return;
  const observer = hostObserver(window, logChanges);
  observer.observe(document, { ...watch, attributeOldValue: true });
  const { addEventListener } = window.EventTarget.prototype;
  const focused = () => rules.dui_changes_state(change.FOCUS);
  for (const type of ["focus", "blur"]) addEventListener.call(window, type, focused, true);
  changeLog = {
    observer,
    styles: scrollStyleRevision,
    controls: controlStateRevision,
    disabled: disabledSheets(),
  };
  rules.dui_changes_start();
}
/** Input and a new window size change what matches without a record. */
export function endChangeLog() {
  changeLog?.observer.disconnect();
  changeLog = undefined;
  rules.dui_changes_end();
}
/** The changes in the form that Rust reads, nothing when they are not all known. */
export function documentChanges() {
  if (!changeLog) return;
  logChanges(changeLog.observer.takeRecords());
  if (
    changeLog.styles !== scrollStyleRevision ||
    !sameSheets(changeLog.disabled, disabledSheets()) ||
    document.adoptedStyleSheets?.length
  )
    rules.dui_changes_state(change.SHEETS);
  if (changeLog.controls !== controlStateRevision) rules.dui_changes_state(change.CONTROLS);
  const length = rules.dui_changes_length();
  return length ? readUnits(rules.dui_changes_units(), length) : undefined;
}
export function currentBatch(saved: Batch, same = true) {
  return !!rules.dui_equivalence_batch(
    same,
    saved.revision === scrollStyleRevision,
    saved.url === window.location.href,
    saved.x === viewportScroll.x && saved.y === viewportScroll.y,
    !!saved.observer.takeRecords().length,
  );
}

export let sweepBatch: (Batch & { digest: string | null; limited: boolean }) | undefined;
export function clearSweepLayout() {
  sweepBatch?.observer.disconnect();
  sweepBatch = undefined;
}
export function saveSweepLayout(doc: Document, digest: string | null, limited: boolean) {
  if (!rules.dui_equivalence_watch(true, checkingSweep, 0)) return;
  sweepBatch = { ...batch(doc, clearSweepLayout), digest, limited };
}
export let siblingBatch:
  | (Batch & { parent: Element; elements: WeakSet<Element>; boxes: Reply })
  | undefined;
export function clearSiblingLayout() {
  siblingBatch?.observer.disconnect();
  siblingBatch = undefined;
}
export function saveSiblingLayout(doc: Document, parent: Element | null, boxes?: Reply | null) {
  clearSiblingLayout();
  if (
    !boxes ||
    !parent ||
    !rules.dui_equivalence_watch(false, checkingSweep, parent.children.length)
  )
    return;
  const clear = () => {
    current.observer.disconnect();
    if (siblingBatch === current) siblingBatch = undefined;
  };
  const current = { parent, elements: new WeakSet(parent.children), boxes, ...batch(doc, clear) };
  siblingBatch = current;
  queueMicrotask(clear);
}

type Indexed = { id: number; path: string };
type Layout = {
  elements: WeakMap<Element, Indexed>;
  boxes: Reply;
  revision: number;
  controlRevision: number;
  url: string;
  observer: MutationObserver;
};
export let equivalentLayout: Layout | undefined;
function clearEquivalentLayout(saved = equivalentLayout) {
  saved?.observer.disconnect();
  if (equivalentLayout === saved) equivalentLayout = undefined;
}
function indexElements(root: Element | null, paths: Set<string>) {
  const elements = new WeakMap<Element, Indexed>();
  if (!root) return elements;
  const pending: { child: Node; path: string; parent: number }[] = [
    { child: root, path: xpath(root), parent: 0 },
  ];
  while (pending.length) {
    const { child, path, parent } = pending.pop()!;
    if (!isElement(child)) continue;
    const id = rules.dui_equivalence_element(parent, paths.has(path));
    elements.set(child, { id, path });
    for (const entry of childPaths(child, path)) pending.push({ ...entry, parent: id });
  }
  return elements;
}

function textNodes(nodes: NodeList) {
  let value = code.EMPTY;
  for (const node of nodes) {
    const text = isText(node);
    putUnits(text ? node.data : "");
    value = rules.dui_equivalence_content(value, text);
  }
  return value;
}
function characterData(data: unknown) {
  putUnits(typeof data === "string" ? data : "");
  return rules.dui_equivalence_content(code.EMPTY, true);
}
function textChange(saved: Layout, record: MutationRecord) {
  const { target } = record;
  const replacement = record.type === "childList";
  const owner = replacement && isElement(target) ? target : target.parentElement;
  if (!owner) return false;
  const old = replacement ? textNodes(record.removedNodes) : characterData(record.oldValue);
  const current = replacement
    ? textNodes(record.addedNodes)
    : characterData((target as CharacterData).data);
  if (saved !== equivalentLayout) return false;
  putUnits(localName(owner));
  return !!rules.dui_equivalence_text(
    saved.elements.get(owner)?.id ?? 0,
    replacement,
    old,
    current,
  );
}
function attributeChange(saved: Layout, record: MutationRecord) {
  const { target, oldValue } = record;
  const html = target instanceof window.HTMLElement;
  const id = html ? (saved.elements.get(target)?.id ?? 0) : 0;
  const name = record.attributeName ?? "";
  const namespaced = !!record.attributeNamespace;
  putUnits(name);
  let action = rules.dui_equivalence_attribute(id, html, namespaced, oldValue === null);
  if (html && action === code.CLASSES) {
    const current = target.getAttribute("class");
    if (oldValue !== current) putUnits((oldValue ?? "") + (current ?? ""));
    action = rules.dui_equivalence_classes(oldValue?.length ?? 0, oldValue === current);
  }
  if (html && action === code.TIMING) {
    const style = target.style;
    const count = style.length;
    if (
      !rules.dui_equivalence_style(count, !!count && style.cssText === target.getAttribute("style"))
    )
      return false;
    for (let i = 0; i < count; i++) {
      putUnits(style.item(i));
      if (!rules.dui_equivalence_delay()) return false;
    }
  }
  // A getter can re-enter measurement and replace this document's proof.
  return saved === equivalentLayout && !!rules.dui_equivalence_apply(id, action);
}
function processRecords(saved: Layout, records: MutationRecord[]) {
  if (
    !rules.dui_equivalence_revision(
      saved.revision === scrollStyleRevision,
      saved.controlRevision === controlStateRevision,
      saved.url === window.location.href,
    )
  )
    return false;
  for (const record of records) {
    if (record.type === "attributes") {
      if (!attributeChange(saved, record)) return false;
    } else if (!textChange(saved, record)) return false;
  }
  return true;
}

export function validateEquivalentLayout() {
  const saved = equivalentLayout;
  if (!saved) return null;
  if (processRecords(saved, saved.observer.takeRecords()) && equivalentLayout === saved)
    return saved;
  clearEquivalentLayout(saved);
  return null;
}
export function isElementInvalidated(saved: Layout, element: Element) {
  return !rules.dui_equivalence_target(
    saved.elements.get(element)?.id ?? 0,
    equivalentLayout === saved,
  );
}
export function saveEquivalentLayout(doc: Document, boxes: Reply) {
  clearEquivalentLayout();
  const inv = boxes._invariance;
  if (!inv || typeof inv !== "object") return;
  rules.dui_equivalence_start(
    inv.attributesComplete === true,
    inv.animationPreservesLayout === true,
  );
  function selectors(kind: number, names?: string[]) {
    if (!Array.isArray(names)) return;
    for (const name of names) {
      if (typeof name !== "string") continue;
      putUnits(name);
      rules.dui_equivalence_selector(kind);
    }
  }
  selectors(code.LAYOUT_ATTRIBUTE, inv.layoutAttributes);
  selectors(code.VISUAL_ATTRIBUTE, inv.subtreeVisualAttributes);
  selectors(code.LAYOUT_CLASS, inv.layoutClasses);
  selectors(code.VISUAL_CLASS, inv.subtreeVisualClasses);
  const elements = indexElements(
    doc.documentElement,
    new Set(Array.isArray(inv.containedSubtrees) ? inv.containedSubtrees : []),
  );
  const observer = hostObserver(window, (records) => {
    if (equivalentLayout === saved && !processRecords(saved, records)) clearEquivalentLayout(saved);
  });
  const saved: Layout = {
    elements,
    boxes,
    revision: scrollStyleRevision,
    controlRevision: controlStateRevision,
    url: window.location.href,
    observer,
  };
  observer.observe(doc, { ...watch, attributeOldValue: true, characterDataOldValue: true });
  equivalentLayout = saved;
}

export function insideUnprovenScroll(element: Element) {
  if (!hasElementScroll) return false;
  for (let p = element.parentElement; p; p = p.parentElement) {
    if (!scrolledElements.has(p)) continue;
    const displaced = !!(p.scrollLeft || p.scrollTop);
    if (rules.dui_equivalence_scroll(displaced, displaced && !!currentScrollEvidence(p)))
      return true;
  }
  return false;
}
export function reuseEquivalentPageExtent(element: Element, key: string) {
  const saved = validateEquivalentLayout();
  if (!saved) return;
  const indexed = saved.elements.get(element);
  const extent = saved.boxes[key]?.pageExtent;
  if (
    rules.dui_equivalence_extent(
      indexed?.id ?? 0,
      indexed?.path === key,
      typeof extent === "number" ? extent : NaN,
    )
  )
    return extent;
}
export function reuseEquivalentIntersectionBox(element: Element, key: string) {
  const saved = validateEquivalentLayout();
  if (!saved) return;
  const indexed = saved.elements.get(element);
  if (!rules.dui_equivalence_target(indexed?.id ?? 0, indexed?.path === key)) return;
  const box = saved.boxes[key];
  const scroll = insideUnprovenScroll(element);
  if (equivalentLayout !== saved) return;
  const decision = rules.dui_equivalence_intersection(
    scroll,
    Object.hasOwn(saved.boxes, key),
    movedIntersections.has(key),
    finiteMeasurement(box),
    !!box?.sizeOnly,
  );
  if (decision === code.PROVEN) return box;
  if (decision === code.UNPROVEN) return null;
  return;
}
