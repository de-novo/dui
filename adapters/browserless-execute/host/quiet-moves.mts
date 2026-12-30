// Moves nodes of the document without loading or ending what they hold. This works inside jsdom, so
// the document in Rust has its own version.
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error As above.
import styleSheets from "jsdom/lib/jsdom/living/css/helpers/stylesheets.js";
import { isElement } from "./node-type.mts";
import { window } from "./sandbox.mjs";

// The page can replace these later.
const { appendChild, removeChild } = window.Node.prototype;
const { querySelectorAll } = window.Element.prototype;
const LOADED = "link, style, iframe, frame";

type Impl = Record<string, unknown> & { isConnected: boolean };
type Sheet = { ownerNode: unknown };
const sheets = new WeakMap<Impl, Sheet>();

function loadedIn(node: Node): Impl[] {
  if (!isElement(node)) return [];
  const below = Reflect.apply(querySelectorAll, node, [LOADED]) as NodeListOf<Element>;
  const elements = node.matches(LOADED) ? [node, ...below] : [...below];
  return elements.map((element) => idlUtils.implForWrapper(element));
}

/** Runs `change` while nothing in `node` loads again or ends. */
function quietly(node: Node, change: () => void) {
  const loaded = loadedIn(node);
  const idle = () => {};
  for (const impl of loaded) {
    if ("sheet" in impl) {
      impl._insertionSteps = idle;
      const sheet = impl.sheet as Sheet | null;
      if (sheet) sheets.set(impl, sheet);
    } else {
      impl._removingSteps = idle;
      impl._postConnectionSteps = idle;
    }
  }
  try {
    change();
  } finally {
    for (const impl of loaded) {
      delete impl._insertionSteps;
      delete impl._removingSteps;
      delete impl._postConnectionSteps;
      const sheet = sheets.get(impl);
      if (sheet && !impl.sheet && impl.isConnected) {
        sheet.ownerNode = impl;
        styleSheets.addStyleSheet(sheet, impl);
      }
    }
  }
}

export function takeOut(node: Node) {
  quietly(node, () => Reflect.apply(removeChild, node.parentNode, [node]));
}

/** Appends a node that `takeOut` took out. */
export function putBack(parent: Node, node: Node) {
  quietly(node, () => Reflect.apply(appendChild, parent, [node]));
}
