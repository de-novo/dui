// Compile the application's inline JavaScript in its own document context.
// Rust selects the owner of each slot. Native slots also own removals.
import path from "node:path";
import { scriptObserver } from "../host/script-observers.mts";
import vm from "node:vm";
import { recordThrown } from "../host/error-handles.mts";
import { isElement } from "../host/node-type.mts";
import { htmlPath } from "../host/options.mts";
import { context, window } from "../host/sandbox.mjs";
import { dom, putUnits, rules } from "../worker-rules.mts";

const sources = new WeakMap<Element, Map<string, string>>();

function update(element: Element, attribute: string, remove: boolean) {
  if (!isElement(element)) return;
  const name = attribute.toLowerCase();
  putUnits(name);
  const action = rules.dui_dom_handler(remove);
  if (action === dom.HANDLER_IGNORE) return;
  const properties = element as unknown as Record<string, unknown>;
  if (action === dom.HANDLER_CLEAR) {
    sources.get(element)?.delete(name);
    try {
      properties[name] = null;
    } catch {
      // Read-only platform objects retain their own behavior.
    }
    return;
  }
  const source = element.getAttribute(name);
  if (source === null) return;
  let known = sources.get(element);
  if (!known) {
    known = new Map();
    sources.set(element, known);
  }
  if (known.get(name) === source) return;
  const filename = `${path.resolve(htmlPath!)}#${name}`;
  try {
    // HTML handler scope includes the document and target element.
    const handler: unknown = vm.runInContext(
      `(function(event){with(document){with(this){\n${source}\n}}})`,
      context,
      { filename },
    );
    properties[name] = handler;
  } catch (error) {
    properties[name] = null;
    recordThrown(error, { type: "event-handler-compile-error", attribute: name });
  }
  known.set(name, source);
}

function scan(element: Element) {
  if (!element.attributes) return;
  for (const attribute of element.attributes) update(element, attribute.name, false);
}

export function installEventHandlerAttributes() {
  for (const element of window.document.querySelectorAll("*")) scan(element);
  const prototype = window.Element.prototype;
  const { setAttribute, removeAttribute } = prototype;
  prototype.setAttribute = function (name, value) {
    name = "".concat(name);
    setAttribute.call(this, name, value);
    update(this, name, false);
  };
  prototype.removeAttribute = function (name) {
    name = "".concat(name);
    removeAttribute.call(this, name);
    update(this, name, true);
  };
  const { dispatchEvent } = window.EventTarget.prototype;
  window.EventTarget.prototype.dispatchEvent = function (event) {
    if (isElement(this) && event?.type) update(this, `on${event.type}`, false);
    return dispatchEvent.call(this, event);
  };
  const observer = scriptObserver(window, (records) => {
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (!isElement(node)) continue;
        scan(node);
        if (node.querySelectorAll) {
          for (const child of node.querySelectorAll("*")) scan(child);
        }
      }
    }
  });
  observer.observe(window.document, { childList: true, subtree: true });
}
