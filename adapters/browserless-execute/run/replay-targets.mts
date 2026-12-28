// Resolve live objects only within a known tree. The address is a sequence
// of element ordinals with explicit shadow and frame crossings, never text.
import { gestureListener } from "./replay-gesture.mts";
import { hasShadowTree } from "../document/mutation-handles.mts";
import { window } from "../host/sandbox.mjs";
import { dom, putUnits, readUnits, rules } from "../worker-rules.mts";

type Tree = Document | ShadowRoot;
export function identifier(id: string) {
  if (id.length > dom.TARGET_ID_UNITS) return;
  putUnits(id);
  if (rules.dui_replay_identifier()) return id;
}

export function realm(element: Element) {
  return element.ownerDocument.defaultView ?? window;
}
function frameDocument(node: Element) {
  const view = realm(node);
  if (!(node instanceof view.HTMLIFrameElement || node instanceof view.HTMLFrameElement)) return;
  if (node.hasAttribute("sandbox") || node.hasAttribute("srcdoc")) return null;
  try {
    const url = new URL(node.src || "about:blank", node.ownerDocument.baseURI);
    if (
      url.href !== "about:blank" &&
      (url.origin === "null" || url.origin !== view.location.origin)
    )
      return null;
    const doc = node.contentDocument;
    if (!doc?.defaultView || doc.defaultView.frameElement !== node) return null;
    if (doc.URL !== "about:blank" && new URL(doc.URL).origin !== view.location.origin) return null;
    return doc;
  } catch {
    return null;
  }
}

export function activeElement() {
  let element = window.document.activeElement;
  for (let depth = 0; element && depth < dom.TARGET_DEPTH; depth++) {
    const next: Element | null | undefined =
      element.shadowRoot?.activeElement ?? frameDocument(element)?.activeElement;
    if (!next) break;
    element = next;
  }
  return element;
}

export function composedParent(node: Element): Element | null {
  if (node.assignedSlot) return node.assignedSlot;
  const root = node.getRootNode();
  if (node.parentElement) return node.parentElement;
  if (root instanceof realm(node).ShadowRoot) return root.host;
  return node.ownerDocument.defaultView?.frameElement ?? null;
}
export function hiddenReason(node: Element) {
  let parent: Element | null = node;
  for (let depth = 0; parent; depth++) {
    if (depth >= dom.TARGET_DEPTH) return "limit";
    if (parent.hasAttribute("inert")) return "inert";
    if (parent.hasAttribute("hidden")) return "hidden";
    if (!parent.assignedSlot && parent.parentElement && hasShadowTree(parent.parentElement))
      return "unassigned";
    if (
      parent.parentElement instanceof realm(parent).HTMLSlotElement &&
      parent.parentElement.assignedNodes().length
    )
      return "unassigned";
    parent = composedParent(parent);
  }
}

function address(path: number[], instance: number) {
  putUnits(String.fromCharCode(...path));
  const size = rules.dui_target_address(instance);
  return readUnits(rules.dui_target_address_units(), size);
}

type Candidate = { node: HTMLElement; path: number[] };
export function bindTargets() {
  const versions = new Map<string, number>();
  const instances = new WeakMap<Element, { path: string; instance: number }>();
  function scoped(node: HTMLElement, path: number[]) {
    const key = path.join(".");
    const seen = instances.get(node);
    const last = versions.get(key) ?? 0;
    if (seen?.path === key && seen.instance === last) return address(path, last);
    versions.set(key, last + 1);
    instances.set(node, { path: key, instance: last + 1 });
    return address(path, last + 1);
  }
  function scan() {
    const omissions = new Map<string, number>();
    const entries: Candidate[] = [];
    const all: Element[] = [];
    const trees: Tree[] = [];
    const ids = new Set<string>();
    const repeated = new Set<string>();
    const roots = new Set<Tree>();
    const omit = (name: string) => omissions.set(name, (omissions.get(name) ?? 0) + 1);
    let remaining = dom.TARGET_LIMIT;
    function walk(parent: Tree | Element, prefix: number[]) {
      if (prefix.length >= dom.TARGET_DEPTH) {
        if (parent.childElementCount) omit("limit");
        return;
      }
      let index = 0;
      for (let node = parent.firstElementChild; node; node = node.nextElementSibling) {
        if (remaining === 0) {
          omit("limit");
          return;
        }
        remaining--;
        const path = prefix.concat(++index);
        const view = realm(node);
        all.push(node);
        if (node.id && node.getRootNode() === window.document) {
          if (ids.has(node.id)) repeated.add(node.id);
          ids.add(node.id);
        }
        if (
          node instanceof view.HTMLElement &&
          (node.matches("button,input,textarea,select") || gestureListener(node))
        ) {
          const reason = hiddenReason(node);
          if (reason) omit(reason);
          else entries.push({ node, path });
        }
        if (node.shadowRoot) enter(node.shadowRoot, path.concat(dom.TARGET_SHADOW));
        else if (hasShadowTree(node)) omit("closed-shadow");
        const frame = frameDocument(node);
        if (frame === null) omit("inaccessible-frame");
        else if (frame) enter(frame, path.concat(dom.TARGET_FRAME));
        walk(node, path);
      }
    }
    function enter(tree: Tree, path: number[]) {
      if (roots.has(tree)) return;
      trees.push(tree);
      roots.add(tree);
      walk(tree, path);
    }
    enter(window.document, []);
    const candidates = [];
    for (const { node, path } of entries) {
      const literal =
        node.getRootNode() === window.document &&
        !repeated.has(node.id) &&
        identifier(node.id) !== undefined;
      const targetId = literal ? node.id : scoped(node, path);
      if (!targetId) {
        omit("address");
        continue;
      }
      if (!literal && ids.has(targetId)) {
        omit("collision");
        continue;
      }
      candidates.push({ node, targetId, scoped: !literal || undefined });
    }
    return { candidates, trees, all, repeated, omissions, omit };
  }
  function resolve(id: string) {
    return scan()
      .candidates.filter((x) => x.scoped && x.targetId === id)
      .map((x) => x.node);
  }
  return { scan, resolve };
}

export type Survey = ReturnType<ReturnType<typeof bindTargets>["scan"]>;
export function treeMarkup(trees: (Document | ShadowRoot)[]) {
  return trees
    .map((tree) => ("documentElement" in tree ? tree.documentElement.outerHTML : tree.innerHTML))
    .join("\u0000");
}
