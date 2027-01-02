// Resolve live objects only within a known tree. The address is a sequence
// of element ordinals with explicit shadow and frame crossings, never text.
import { hasShadowTree } from "../document/mutation-handles.mts";
import { observedOwner } from "../host/node-type.mts";
import { window } from "../host/sandbox.mjs";
import { dom, putUnits, readUnits, replay, rules } from "../worker-rules.mts";

type Tree = Document | ShadowRoot;
export function identifier(id: string) {
  if (isShort(id) && rules.dui_replay_identifier()) return id;
}

/** Puts an id that the rules can take in full before them. */
export function isShort(id: string) {
  if (id.length > dom.TARGET_ID_UNITS) return false;
  putUnits(id);
  return true;
}
const inMainTree = (node: Element) => node.getRootNode() === window.document;

export function realm(element: Element) {
  return observedOwner(element)!.defaultView ?? window;
}
function frameDocument(node: Element) {
  const view = realm(node);
  if (!(node instanceof view.HTMLIFrameElement || node instanceof view.HTMLFrameElement)) return;
  if (node.hasAttribute("sandbox") || node.hasAttribute("srcdoc")) return null;
  try {
    const { origin } = view.location;
    const url = new URL(node.src || "about:blank", observedOwner(node)!.baseURI);
    const blank = url.href === "about:blank";
    if (!rules.dui_target_frame(blank, url.origin === "null", url.origin === origin)) return null;
    const doc = node.contentDocument;
    if (!doc?.defaultView || doc.defaultView.frameElement !== node) return null;
    const shown = new URL(doc.URL);
    const empty = doc.URL === "about:blank";
    return rules.dui_target_frame(empty, false, shown.origin === origin) ? doc : null;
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
  return observedOwner(node)?.defaultView?.frameElement ?? null;
}
/** The rule's code for why a target takes no input, or zero. */
export function hiddenReason(node: Element): number {
  let parent: Element | null = node;
  for (let depth = 0; parent; depth++) {
    const above: Element | null = parent.parentElement;
    const unassigned =
      !!above &&
      ((!parent.assignedSlot && !!hasShadowTree(above)) ||
        (above instanceof realm(parent).HTMLSlotElement && above.assignedNodes().length > 0));
    const [inert, hidden] = [parent.hasAttribute("inert"), parent.hasAttribute("hidden")];
    const reason = rules.dui_target_hidden(depth, inert, hidden, unassigned);
    if (reason) return reason;
    parent = composedParent(parent);
  }
  return 0;
}

type Candidate = { node: HTMLElement; path: number[] };
export function bindTargets(gestureListener: (node: HTMLElement) => boolean) {
  // Rust counts the nodes that stood at a path. A node keeps the ticket of its place.
  const tickets = new WeakMap<Element, number>();
  function scoped(node: HTMLElement, path: number[]) {
    putUnits(String.fromCharCode(...path));
    tickets.set(node, rules.dui_target_ticket(tickets.get(node) ?? 0));
    const size = rules.dui_target_address();
    return readUnits(rules.dui_target_address_units(), size);
  }
  // The rules hold the ids, the budget and the omissions of the last scan.
  function scan() {
    const entries: Candidate[] = [];
    const all: Element[] = [];
    const trees: Tree[] = [];
    const roots = new Set<Tree>();
    rules.dui_survey_begin();
    function walk(parent: Tree | Element, prefix: number[]) {
      if (!rules.dui_survey_enters(prefix.length, parent.childElementCount > 0)) return;
      let index = 0;
      for (let node = parent.firstElementChild; node; node = node.nextElementSibling) {
        if (!rules.dui_survey_takes()) return;
        const path = prefix.concat(++index);
        const view = realm(node);
        all.push(node);
        if (node.id && inMainTree(node) && isShort(node.id)) rules.dui_survey_id();
        if (
          node instanceof view.HTMLElement &&
          (node.matches("button,input,textarea,select,a[href]") || gestureListener(node))
        ) {
          const reason = hiddenReason(node);
          if (reason) rules.dui_survey_omit(reason);
          else entries.push({ node, path });
        }
        if (node.shadowRoot) enter(node.shadowRoot, path.concat(dom.TARGET_SHADOW));
        else if (hasShadowTree(node)) rules.dui_survey_omit(dom.OMIT_CLOSED_SHADOW);
        const frame = frameDocument(node);
        if (frame === null) rules.dui_survey_omit(dom.OMIT_FRAME);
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
      if (inMainTree(node) && isShort(node.id) && rules.dui_survey_literal()) {
        candidates.push({ node, targetId: node.id, scoped: undefined });
        continue;
      }
      const targetId = scoped(node, path);
      putUnits(targetId);
      if (rules.dui_survey_scoped()) candidates.push({ node, targetId, scoped: true });
    }
    return { candidates, trees, all };
  }
  function resolve(id: string) {
    return scan()
      .candidates.filter((x) => x.scoped && x.targetId === id)
      .map((x) => x.node);
  }
  return { scan, resolve };
}

const reasons: Readonly<Record<number, string>> = replay.omissions;
/** What the last scan left out, and the page that was read from it. */
export function omissions() {
  const found = [];
  for (let reason; (reason = rules.dui_survey_reason(found.length));)
    found.push({ reason: reasons[reason], count: rules.dui_survey_omitted(reason) });
  return found;
}

export type Survey = ReturnType<ReturnType<typeof bindTargets>["scan"]>;
export function treeMarkup(trees: (Document | ShadowRoot)[]) {
  return trees
    .map((tree) => ("documentElement" in tree ? tree.documentElement.outerHTML : tree.innerHTML))
    .join("\u0000");
}
